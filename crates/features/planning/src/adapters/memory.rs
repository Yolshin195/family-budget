//! In-memory адаптер для тестов (только cfg(test)).

use std::sync::Mutex;

use async_trait::async_trait;
use chrono::NaiveDate;
use kernel::error::{AppError, AppResult};
use uuid::Uuid;

use crate::domain::{Plan, TrashedPlan};
use crate::ports::PlanRepository;

#[derive(Default)]
pub struct InMemoryPlanRepository {
    plans: Mutex<Vec<Plan>>,
    trash: Mutex<Vec<TrashedPlan>>,
    skips: Mutex<Vec<(Uuid, Uuid, NaiveDate)>>,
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

    async fn trash(&self, project_id: Uuid, id: Uuid, by: Uuid) -> AppResult<bool> {
        let mut rows = self.plans.lock().unwrap();
        let Some(i) = rows.iter().position(|p| p.project_id == project_id && p.id == id) else { return Ok(false) };
        let t = TrashedPlan { plan: rows.remove(i), deleted_at: chrono::Utc::now(), deleted_by: Some(by) };
        self.trash.lock().unwrap().insert(0, t);
        Ok(true)
    }

    async fn restore(&self, project_id: Uuid, id: Uuid) -> AppResult<bool> {
        let mut trash = self.trash.lock().unwrap();
        let Some(i) = trash.iter().position(|t| t.plan.project_id == project_id && t.plan.id == id) else {
            return Ok(false);
        };
        self.plans.lock().unwrap().push(trash.remove(i).plan);
        Ok(true)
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
        Ok((n - plans.len() - trash.len()) as u64)
    }
}
