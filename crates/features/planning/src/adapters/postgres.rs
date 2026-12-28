//! Исходящий адаптер: PostgreSQL (таблицы `fb_plans`, `fb_plan_skips`).

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use kernel::error::{AppError, AppResult};
use kernel::i18n::Lang;
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{Name, Plan, Recurrence, TrashedPlan};
use crate::loan::{Change, Loan, LoanKind, SkipChange};
use crate::ports::PlanRepository;

macro_rules! columns {
    () => {
        "id, project_id, name, name_lang, name_ru, name_en, name_th, tx_kind, account_code, category_code, \
                       amount, recurrence, interval_n, start_on, end_on, active, created_by, to_account_code, series_id, effective_from, for_person_code"
    };
}

pub struct PostgresPlanRepository {
    pool: PgPool,
}

impl PostgresPlanRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    project_id: Uuid,
    name: String,
    name_lang: String,
    name_ru: Option<String>,
    name_en: Option<String>,
    name_th: Option<String>,
    tx_kind: String,
    account_code: String,
    category_code: Option<String>,
    to_account_code: Option<String>,
    amount: Decimal,
    recurrence: String,
    interval_n: i32,
    start_on: NaiveDate,
    end_on: Option<NaiveDate>,
    active: bool,
    created_by: Uuid,
    series_id: Uuid,
    effective_from: Option<NaiveDate>,
    for_person_code: Option<String>,
}

#[derive(sqlx::FromRow)]
struct TrashedRow {
    #[sqlx(flatten)]
    plan: Row,
    deleted_at: DateTime<Utc>,
    deleted_by: Option<Uuid>,
}

impl TryFrom<Row> for Plan {
    type Error = AppError;

    fn try_from(r: Row) -> Result<Self, AppError> {
        let bad = |c: &str, v: &str| AppError::Internal(anyhow::anyhow!("fb_plans.{c}: неизвестное значение '{v}'"));
        Ok(Plan {
            id: r.id,
            project_id: r.project_id,
            name: Name {
                lang: Lang::parse(&r.name_lang).ok_or_else(|| bad("name_lang", &r.name_lang))?,
                text: r.name,
                ru: r.name_ru,
                en: r.name_en,
                th: r.name_th,
            },
            tx_kind: r.tx_kind,
            account_code: r.account_code,
            category_code: r.category_code,
            to_account_code: r.to_account_code,
            amount: r.amount,
            recurrence: Recurrence::parse(&r.recurrence).ok_or_else(|| bad("recurrence", &r.recurrence))?,
            interval: r.interval_n.max(1) as u32,
            start_on: r.start_on,
            end_on: r.end_on,
            active: r.active,
            created_by: r.created_by,
            series_id: r.series_id,
            effective_from: r.effective_from,
            for_person_code: r.for_person_code,
        })
    }
}

#[derive(sqlx::FromRow)]
struct LoanRow {
    id: Uuid,
    project_id: Uuid,
    loan_kind: String,
    debt: Option<Decimal>,
    debt_on: Option<NaiveDate>,
    closed_on: Option<NaiveDate>,
}

impl TryFrom<LoanRow> for Loan {
    type Error = AppError;

    fn try_from(r: LoanRow) -> Result<Self, AppError> {
        let kind = LoanKind::parse(&r.loan_kind).ok_or_else(|| {
            AppError::Internal(anyhow::anyhow!("fb_loans.loan_kind: неизвестное значение '{}'", r.loan_kind))
        })?;
        Ok(Loan { id: r.id, project_id: r.project_id, kind, debt: r.debt, debt_on: r.debt_on, closed_on: r.closed_on })
    }
}

async fn insert<'e>(db: impl sqlx::PgExecutor<'e>, p: &Plan) -> AppResult<()> {
    sqlx::query(concat!(
        "INSERT INTO fb_plans (",
        columns!(),
        ") VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)"
    ))
    .bind(p.id)
    .bind(p.project_id)
    .bind(&p.name.text)
    .bind(p.name.lang.upper())
    .bind(&p.name.ru)
    .bind(&p.name.en)
    .bind(&p.name.th)
    .bind(&p.tx_kind)
    .bind(&p.account_code)
    .bind(&p.category_code)
    .bind(p.amount)
    .bind(p.recurrence.as_str())
    .bind(p.interval as i32)
    .bind(p.start_on)
    .bind(p.end_on)
    .bind(p.active)
    .bind(p.created_by)
    .bind(&p.to_account_code)
    .bind(p.series_id)
    .bind(p.effective_from)
    .bind(&p.for_person_code)
    .execute(db)
    .await?;
    Ok(())
}

async fn update<'e>(db: impl sqlx::PgExecutor<'e>, p: &Plan) -> AppResult<()> {
    let res = sqlx::query(
        "UPDATE fb_plans SET name=$3, name_lang=$4, name_ru=$5, name_en=$6, name_th=$7, tx_kind=$8, account_code=$9, \
         category_code=$10, amount=$11, recurrence=$12, interval_n=$13, start_on=$14, end_on=$15, active=$16, \
         to_account_code=$17, effective_from=$18, for_person_code=$19 \
         WHERE project_id=$1 AND id=$2 AND deleted_at IS NULL",
    )
    .bind(p.project_id)
    .bind(p.id)
    .bind(&p.name.text)
    .bind(p.name.lang.upper())
    .bind(&p.name.ru)
    .bind(&p.name.en)
    .bind(&p.name.th)
    .bind(&p.tx_kind)
    .bind(&p.account_code)
    .bind(&p.category_code)
    .bind(p.amount)
    .bind(p.recurrence.as_str())
    .bind(p.interval as i32)
    .bind(p.start_on)
    .bind(p.end_on)
    .bind(p.active)
    .bind(&p.to_account_code)
    .bind(p.effective_from)
    .bind(&p.for_person_code)
    .execute(db)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(p.id.to_string()));
    }
    Ok(())
}

#[async_trait]
impl PlanRepository for PostgresPlanRepository {
    async fn insert(&self, p: &Plan) -> AppResult<()> {
        insert(&self.pool, p).await
    }

    async fn update(&self, p: &Plan) -> AppResult<()> {
        update(&self.pool, p).await
    }

    async fn continue_series(&self, old: &Plan, next: &Plan) -> AppResult<()> {
        let mut tx = self.pool.begin().await?;
        update(&mut *tx, old).await?;
        insert(&mut *tx, next).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn find(&self, project_id: Uuid, id: Uuid) -> AppResult<Option<Plan>> {
        let row: Option<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM fb_plans WHERE project_id=$1 AND id=$2 AND deleted_at IS NULL"
        ))
        .bind(project_id)
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        row.map(Plan::try_from).transpose()
    }

    async fn list(&self, project_id: Uuid) -> AppResult<Vec<Plan>> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM fb_plans WHERE project_id=$1 AND deleted_at IS NULL ORDER BY start_on, id"
        ))
        .bind(project_id)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(Plan::try_from).collect()
    }

    async fn trash(&self, project_id: Uuid, ids: &[Uuid], by: Uuid) -> AppResult<bool> {
        let res = sqlx::query(
            "UPDATE fb_plans SET deleted_at=now(), deleted_by=$3 \
             WHERE project_id=$1 AND id = ANY($2) AND deleted_at IS NULL",
        )
        .bind(project_id)
        .bind(ids)
        .bind(by)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    async fn restore(&self, project_id: Uuid, ids: &[Uuid]) -> AppResult<bool> {
        let res = sqlx::query(
            "UPDATE fb_plans SET deleted_at=NULL, deleted_by=NULL \
             WHERE project_id=$1 AND id = ANY($2) AND deleted_at IS NOT NULL",
        )
        .bind(project_id)
        .bind(ids)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    async fn trashed(&self, project_id: Uuid) -> AppResult<Vec<TrashedPlan>> {
        let rows: Vec<TrashedRow> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            ", deleted_at, deleted_by FROM fb_plans WHERE project_id=$1 AND deleted_at IS NOT NULL \
             ORDER BY deleted_at DESC, id"
        ))
        .bind(project_id)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|r| Ok(TrashedPlan { plan: r.plan.try_into()?, deleted_at: r.deleted_at, deleted_by: r.deleted_by }))
            .collect()
    }

    async fn assign(&self, project_id: Uuid, ids: &[Uuid], person: Option<&str>) -> AppResult<u64> {
        let res = sqlx::query(
            "UPDATE fb_plans SET for_person_code=$3 WHERE project_id=$1 AND id = ANY($2) AND deleted_at IS NULL",
        )
        .bind(project_id)
        .bind(ids)
        .bind(person)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }

    async fn uses_category(&self, project_id: Uuid, code: &str) -> AppResult<bool> {
        Ok(sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM fb_plans WHERE project_id=$1 AND category_code=$2)")
            .bind(project_id)
            .bind(code)
            .fetch_one(&self.pool)
            .await?)
    }

    async fn loans(&self, project_id: Uuid) -> AppResult<Vec<Loan>> {
        let rows: Vec<LoanRow> = sqlx::query_as(
            "SELECT id, project_id, loan_kind, debt, debt_on, closed_on FROM fb_loans WHERE project_id=$1 ORDER BY created_at, id",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter().map(Loan::try_from).collect()
    }

    async fn amounts(&self, project_id: Uuid) -> AppResult<Vec<(Uuid, NaiveDate, Decimal)>> {
        Ok(sqlx::query_as("SELECT plan_id, plan_date, amount FROM fb_plan_amounts WHERE project_id=$1")
            .bind(project_id)
            .fetch_all(&self.pool)
            .await?)
    }

    async fn moves(&self, project_id: Uuid) -> AppResult<Vec<(Uuid, NaiveDate, NaiveDate)>> {
        Ok(sqlx::query_as(
            "SELECT plan_id, plan_date, moved_to FROM fb_plan_skips WHERE project_id=$1 AND moved_to IS NOT NULL",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await?)
    }

    async fn apply(&self, project_id: Uuid, change: &Change) -> AppResult<()> {
        let mut tx = self.pool.begin().await?;
        for p in &change.update {
            update(&mut *tx, p).await?;
        }
        for p in &change.insert {
            insert(&mut *tx, p).await?;
        }
        if let Some(l) = &change.loan {
            sqlx::query(
                "INSERT INTO fb_loans (id, project_id, loan_kind, debt, debt_on, closed_on) VALUES ($1,$2,$3,$4,$5,$6) \
                 ON CONFLICT (id) DO UPDATE SET debt=$4, debt_on=$5, closed_on=$6 WHERE fb_loans.project_id=$2",
            )
            .bind(l.id)
            .bind(project_id)
            .bind(l.kind.as_str())
            .bind(l.debt)
            .bind(l.debt_on)
            .bind(l.closed_on)
            .execute(&mut *tx)
            .await?;
        }
        for (plan, amounts) in &change.amounts {
            sqlx::query("DELETE FROM fb_plan_amounts WHERE project_id=$1 AND plan_id=$2")
                .bind(project_id)
                .bind(plan)
                .execute(&mut *tx)
                .await?;
            let (dates, sums): (Vec<NaiveDate>, Vec<Decimal>) = amounts.iter().map(|(d, a)| (*d, *a)).unzip();
            sqlx::query(
                "INSERT INTO fb_plan_amounts (plan_id, project_id, plan_date, amount) \
                 SELECT $1, $2, x.d, x.a FROM UNNEST($3::date[], $4::numeric[]) AS x(d, a)",
            )
            .bind(plan)
            .bind(project_id)
            .bind(dates)
            .bind(sums)
            .execute(&mut *tx)
            .await?;
        }
        for s in &change.skips {
            let q = match s {
                SkipChange::Add { plan, date, by, moved_to } => sqlx::query(
                    "INSERT INTO fb_plan_skips (project_id, plan_id, plan_date, skipped_by, moved_to) \
                     VALUES ($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
                )
                .bind(project_id)
                .bind(plan)
                .bind(date)
                .bind(by)
                .bind(moved_to),
                SkipChange::Remove { plan, date } => {
                    sqlx::query("DELETE FROM fb_plan_skips WHERE project_id=$1 AND plan_id=$2 AND plan_date=$3")
                        .bind(project_id)
                        .bind(plan)
                        .bind(date)
                }
                SkipChange::Move { plan, date, to } => sqlx::query(
                    "UPDATE fb_plan_skips SET moved_to=$4 WHERE project_id=$1 AND plan_id=$2 AND plan_date=$3",
                )
                .bind(project_id)
                .bind(plan)
                .bind(date)
                .bind(to),
            };
            q.execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn skips(&self, project_id: Uuid, from: NaiveDate, to: NaiveDate) -> AppResult<Vec<(Uuid, NaiveDate)>> {
        Ok(sqlx::query_as(
            "SELECT plan_id, plan_date FROM fb_plan_skips WHERE project_id=$1 AND plan_date BETWEEN $2 AND $3",
        )
        .bind(project_id)
        .bind(from)
        .bind(to)
        .fetch_all(&self.pool)
        .await?)
    }

    async fn add_skip(&self, project_id: Uuid, plan_id: Uuid, date: NaiveDate, by: Uuid) -> AppResult<()> {
        sqlx::query("INSERT INTO fb_plan_skips (plan_id, plan_date, project_id, skipped_by) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(plan_id)
            .bind(date)
            .bind(project_id)
            .bind(by)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn remove_skip(&self, project_id: Uuid, plan_id: Uuid, date: NaiveDate) -> AppResult<()> {
        sqlx::query("DELETE FROM fb_plan_skips WHERE project_id=$1 AND plan_id=$2 AND plan_date=$3")
            .bind(project_id)
            .bind(plan_id)
            .bind(date)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn purge(&self, project_id: Uuid) -> AppResult<u64> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM fb_plan_skips WHERE project_id = $1").bind(project_id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM fb_plan_amounts WHERE project_id = $1").bind(project_id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM fb_loans WHERE project_id = $1").bind(project_id).execute(&mut *tx).await?;
        let r = sqlx::query("DELETE FROM fb_plans WHERE project_id = $1").bind(project_id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(r.rows_affected())
    }
}
