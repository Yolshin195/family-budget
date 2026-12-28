//! In-memory адаптер для тестов (только cfg(test)).

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use chrono::NaiveDate;
use kernel::error::{AppError, AppResult};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::domain::{Plan, TrashedPlan};
use crate::loan::{Amounts, Change, Loan, SkipChange};
use crate::ports::PlanRepository;

#[derive(Default)]
pub struct InMemoryPlanRepository {
    plans: Mutex<Vec<Plan>>,
    trash: Mutex<Vec<TrashedPlan>>,
    skips: Mutex<Vec<(Uuid, Uuid, NaiveDate)>>,
    loans: Mutex<Vec<Loan>>,
    /// (проект, план) → свои суммы дат.
    amounts: Mutex<HashMap<(Uuid, Uuid), Amounts>>,
    /// (проект, план, дата) → куда перенесён пропуск.
    moves: Mutex<HashMap<(Uuid, Uuid, NaiveDate), NaiveDate>>,
}

#[async_trait]
impl PlanRepository for InMemoryPlanRepository {
    async fn insert(&self, plan: &Plan) -> AppResult<()> {
        self.plans.lock().unwrap().push(plan.clone());
        Ok(())
    }

    async fn update(&self, plan: &Plan) -> AppResult<()> {
        let mut rows = self.plans.lock().unwrap();
        let row = rows.iter_mut().find(|p| p.project_id == plan.project_id && p.id == plan.id);
        *row.ok_or_else(|| AppError::NotFound(plan.id.to_string()))? = plan.clone();
        Ok(())
    }

    async fn continue_series(&self, old: &Plan, next: &Plan) -> AppResult<()> {
        self.update(old).await?;
        self.insert(next).await
    }

    async fn find(&self, project_id: Uuid, id: Uuid) -> AppResult<Option<Plan>> {
        Ok(self.plans.lock().unwrap().iter().find(|p| p.project_id == project_id && p.id == id).cloned())
    }

    async fn list(&self, project_id: Uuid) -> AppResult<Vec<Plan>> {
        Ok(self.plans.lock().unwrap().iter().filter(|p| p.project_id == project_id).cloned().collect())
    }

    async fn trash(&self, project_id: Uuid, ids: &[Uuid], by: Uuid) -> AppResult<bool> {
        let mut rows = self.plans.lock().unwrap();
        let (gone, left): (Vec<Plan>, Vec<Plan>) =
            rows.drain(..).partition(|p| p.project_id == project_id && ids.contains(&p.id));
        *rows = left;
        let found = !gone.is_empty();
        let deleted_at = chrono::Utc::now();
        let gone = gone.into_iter().map(|plan| TrashedPlan { plan, deleted_at, deleted_by: Some(by) });
        self.trash.lock().unwrap().splice(0..0, gone);
        Ok(found)
    }

    async fn restore(&self, project_id: Uuid, ids: &[Uuid]) -> AppResult<bool> {
        let mut trash = self.trash.lock().unwrap();
        let (back, left): (Vec<TrashedPlan>, Vec<TrashedPlan>) =
            trash.drain(..).partition(|t| t.plan.project_id == project_id && ids.contains(&t.plan.id));
        *trash = left;
        let found = !back.is_empty();
        self.plans.lock().unwrap().extend(back.into_iter().map(|t| t.plan));
        Ok(found)
    }

    async fn loans(&self, project_id: Uuid) -> AppResult<Vec<Loan>> {
        Ok(self.loans.lock().unwrap().iter().filter(|l| l.project_id == project_id).cloned().collect())
    }

    async fn amounts(&self, project_id: Uuid) -> AppResult<Vec<(Uuid, NaiveDate, Decimal)>> {
        let all = self.amounts.lock().unwrap();
        let mine = all.iter().filter(|(k, _)| k.0 == project_id);
        Ok(mine.flat_map(|(k, a)| a.iter().map(|(d, v)| (k.1, *d, *v))).collect())
    }

    async fn moves(&self, project_id: Uuid) -> AppResult<Vec<(Uuid, NaiveDate, NaiveDate)>> {
        let all = self.moves.lock().unwrap();
        Ok(all.iter().filter(|(k, _)| k.0 == project_id).map(|(k, to)| (k.1, k.2, *to)).collect())
    }

    async fn apply(&self, project_id: Uuid, change: &Change) -> AppResult<()> {
        for p in &change.update {
            self.update(p).await?;
        }
        self.plans.lock().unwrap().extend(change.insert.iter().cloned());
        if let Some(l) = &change.loan {
            let mut loans = self.loans.lock().unwrap();
            loans.retain(|x| x.id != l.id);
            loans.push(l.clone());
        }
        for (plan, a) in &change.amounts {
            self.amounts.lock().unwrap().insert((project_id, *plan), a.clone());
        }
        for s in &change.skips {
            let (key, to) = match s {
                SkipChange::Add { plan, date, by, moved_to } => {
                    self.add_skip(project_id, *plan, *date, *by).await?;
                    ((project_id, *plan, *date), *moved_to)
                }
                SkipChange::Remove { plan, date } => {
                    self.remove_skip(project_id, *plan, *date).await?;
                    ((project_id, *plan, *date), None)
                }
                SkipChange::Move { plan, date, to } => ((project_id, *plan, *date), *to),
            };
            let mut moves = self.moves.lock().unwrap();
            match to {
                Some(to) => moves.insert(key, to),
                None => moves.remove(&key),
            };
        }
        Ok(())
    }

    async fn trashed(&self, project_id: Uuid) -> AppResult<Vec<TrashedPlan>> {
        Ok(self.trash.lock().unwrap().iter().filter(|t| t.plan.project_id == project_id).cloned().collect())
    }

    async fn assign(&self, project_id: Uuid, ids: &[Uuid], person: Option<&str>) -> AppResult<u64> {
        let mut n = 0;
        for p in self.plans.lock().unwrap().iter_mut().filter(|p| p.project_id == project_id && ids.contains(&p.id)) {
            p.for_person_code = person.map(Into::into);
            n += 1;
        }
        Ok(n)
    }

    async fn uses_category(&self, project_id: Uuid, code: &str) -> AppResult<bool> {
        let on = |p: &Plan| p.project_id == project_id && p.category_code.as_deref() == Some(code);
        Ok(self.plans.lock().unwrap().iter().any(on) || self.trash.lock().unwrap().iter().any(|t| on(&t.plan)))
    }

    async fn skips(&self, project_id: Uuid, from: NaiveDate, to: NaiveDate) -> AppResult<Vec<(Uuid, NaiveDate)>> {
        Ok(self
            .skips
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.0 == project_id && s.2 >= from && s.2 <= to)
            .map(|s| (s.1, s.2))
            .collect())
    }

    async fn add_skip(&self, project_id: Uuid, plan_id: Uuid, date: NaiveDate, _by: Uuid) -> AppResult<()> {
        let mut s = self.skips.lock().unwrap();
        if !s.contains(&(project_id, plan_id, date)) {
            s.push((project_id, plan_id, date));
        }
        Ok(())
    }

    async fn remove_skip(&self, project_id: Uuid, plan_id: Uuid, date: NaiveDate) -> AppResult<()> {
        self.skips.lock().unwrap().retain(|s| *s != (project_id, plan_id, date));
        Ok(())
    }

    async fn purge(&self, project_id: Uuid) -> AppResult<u64> {
        let mut plans = self.plans.lock().unwrap();
        let mut trash = self.trash.lock().unwrap();
        let n = plans.len() + trash.len();
        plans.retain(|p| p.project_id != project_id);
        trash.retain(|t| t.plan.project_id != project_id);
        self.skips.lock().unwrap().retain(|s| s.0 != project_id);
        self.loans.lock().unwrap().retain(|l| l.project_id != project_id);
        self.amounts.lock().unwrap().retain(|k, _| k.0 != project_id);
        Ok((n - plans.len() - trash.len()) as u64)
    }
}
