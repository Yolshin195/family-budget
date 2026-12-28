//! Тесты use cases «Планирования»: in-memory хранилище + фейковые порты.

use std::str::FromStr;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use kernel::error::{AppError, AppResult};
use kernel::i18n::Lang;
use kernel::testing::TestDb;
use kernel::web::Choice;
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::adapters::memory::InMemoryPlanRepository;
use crate::adapters::postgres::PostgresPlanRepository;
use crate::domain::Due;
use crate::dto::PlanInput;
use crate::ports::{
    AccountsLookup, CategoriesLookup, Deps, PaidRef, PaymentsLookup, PeopleLookup, PersonInfo, PlanRepository,
    RatesLookup,
};
use crate::service::PlanningService;

#[derive(Default)]
struct FakePayments(Mutex<Vec<PaidRef>>);
struct FakeAccounts;
struct FakeCategories;

#[async_trait::async_trait]
impl PaymentsLookup for Arc<FakePayments> {
    async fn paid(&self, _p: Uuid, from: NaiveDate, to: NaiveDate) -> AppResult<Vec<PaidRef>> {
        Ok(self.0.lock().unwrap().iter().filter(|x| x.plan_date >= from && x.plan_date <= to).cloned().collect())
    }
}

#[async_trait::async_trait]
impl AccountsLookup for FakeAccounts {
    async fn exists(&self, _p: Uuid, code: &str) -> AppResult<bool> {
        Ok(code == "CARD" || code == "SAVINGS")
    }
    async fn choices(&self, _p: Uuid, _l: Lang) -> AppResult<Vec<Choice>> {
        Ok(vec![])
    }
    async fn currencies(&self, _p: Uuid) -> AppResult<Vec<(String, String)>> {
        Ok(vec![("CARD".into(), "THB".into()), ("SAVINGS".into(), "RUB".into())])
    }
}

struct FakeRates;

#[async_trait::async_trait]
impl RatesLookup for FakeRates {
    async fn all(&self, _p: Uuid) -> AppResult<Vec<(String, NaiveDate, Decimal)>> {
        Ok(vec![("RUB".into(), NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), Decimal::from_str("0.4").unwrap())])
    }
}

#[async_trait::async_trait]
impl CategoriesLookup for FakeCategories {
    async fn kind_of(&self, _p: Uuid, code: &str) -> AppResult<Option<String>> {
        Ok(match code {
            "RENT" => Some("EXPENSE".into()),
            "SALARY" => Some("INCOME".into()),
            _ => None,
        })
    }
    async fn choices(&self, _p: Uuid, _l: Lang) -> AppResult<Vec<Choice>> {
        Ok(vec![])
    }
    async fn titles(&self, _p: Uuid, _l: Lang) -> AppResult<Vec<(String, String)>> {
        Ok(vec![])
    }
}

/// Анна — участница, Марк — ребёнок без аккаунта, няня — в архиве (или пока нет: `nanny_archived`).
#[derive(Default)]
struct FakePeople {
    nanny_archived: std::sync::atomic::AtomicBool,
}

#[async_trait::async_trait]
impl PeopleLookup for Arc<FakePeople> {
    async fn all(&self, _p: Uuid, _l: Lang) -> AppResult<Vec<PersonInfo>> {
        let person = |code: &str, title: &str, archived| PersonInfo {
            code: code.into(),
            title: title.into(),
            user_id: None,
            archived,
        };
        let gone = self.nanny_archived.load(std::sync::atomic::Ordering::Relaxed);
        Ok(vec![person("ANNA", "Анна", false), person("MARK", "Марк", false), person("NANNY", "Няня", gone)])
    }
}

fn setup() -> (PlanningService, Arc<FakePayments>) {
    let (svc, payments, _) = setup_on(Arc::new(InMemoryPlanRepository::default()));
    (svc, payments)
}

fn setup_on(repo: Arc<dyn PlanRepository>) -> (PlanningService, Arc<FakePayments>, Arc<FakePeople>) {
    let payments = Arc::new(FakePayments::default());
    let people = Arc::new(FakePeople::default());
    let svc = PlanningService::new(
        repo,
        Deps {
            payments: Arc::new(payments.clone()),
            accounts: Arc::new(FakeAccounts),
            categories: Arc::new(FakeCategories),
            rates: Arc::new(FakeRates),
            people: Arc::new(people.clone()),
        },
    );
    (svc, payments, people)
}

/// Хранилища для теста: in-memory и, если задан `TEST_DATABASE_URL`, PostgreSQL (техдолг #10).
async fn repos(name: &str) -> Vec<(&'static str, Arc<dyn PlanRepository>, Option<TestDb>)> {
    let mut out: Vec<(&'static str, Arc<dyn PlanRepository>, Option<TestDb>)> =
        vec![("memory", Arc::new(InMemoryPlanRepository::default()), None)];
    if let Some(db) = TestDb::migrated(name, vec![sqlx::migrate!("./migrations")]).await {
        out.push(("postgres", Arc::new(PostgresPlanRepository::new(db.pool.clone())), Some(db)));
    }
    out
}

fn d(m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, day).unwrap()
}

fn rent() -> PlanInput {
    PlanInput {
        name: "Аренда".into(),
        name_lang: "RU".into(),
        name_ru: None,
        name_en: Some("Rent".into()),
        name_th: None,
        tx_kind: "EXPENSE".into(),
        account_code: "card".into(),
        category_code: Some("rent".into()),
        to_account_code: None,
        amount: Decimal::from(15000),
        recurrence: "MONTHLY".into(),
        interval: 1,
        start_on: d(1, 5),
        end_on: None,
        active: true,
        for_person_code: None,
    }
}

#[tokio::test]
async fn calendar_statuses() {
    let (svc, payments) = setup();
    let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
    let plan = svc.create(p, u, rent()).await.unwrap();
    // сентябрь оплачен, август пропущен, октябрь — сегодня 09.10 → просрочен (5-е прошло), ноябрь ожидается
    payments.0.lock().unwrap().push(PaidRef {
        plan_id: plan.id,
        plan_date: d(9, 5),
        transaction_id: Uuid::new_v4(),
        amount: Decimal::from_str("15200").unwrap(),
        currency: "THB".into(),
        paid_on: d(9, 6),
    });
    svc.skip(p, u, plan.id, d(8, 5)).await.unwrap();
    let occ = svc.occurrences(p, d(8, 1), d(11, 30), d(10, 9)).await.unwrap();
    let st: Vec<_> = occ.iter().map(|o| (o.date, o.status.as_str())).collect();
    assert_eq!(st, vec![(d(8, 5), "SKIPPED"), (d(9, 5), "PAID"), (d(10, 5), "OVERDUE"), (d(11, 5), "EXPECTED")]);
    assert_eq!(occ[1].paid_amount, Some(Decimal::from(15200)));
    assert_eq!(occ[1].shown_amount(), (Decimal::from(15200), "THB"), "у оплаченного — сумма и валюта оплаты");
    assert_eq!(occ[3].shown_amount(), (Decimal::from(15000), "THB"), "у ожидаемого — план в валюте счёта");
    // нельзя пропустить оплаченное и дату вне правила
    assert!(matches!(svc.skip(p, u, plan.id, d(9, 5)).await.unwrap_err(), AppError::Conflict(_)));
    assert!(matches!(svc.skip(p, u, plan.id, d(9, 6)).await.unwrap_err(), AppError::NotFound(_)));
    svc.unskip(p, plan.id, d(8, 5)).await.unwrap();
    assert_eq!(svc.occurrence(p, plan.id, d(8, 5), d(10, 9)).await.unwrap().status, "OVERDUE");
}

#[tokio::test]
async fn category_kind_and_refs() {
    let (svc, _) = setup();
    let mut bad = rent();
    bad.category_code = Some("SALARY".into());
    assert!(matches!(svc.create(Uuid::new_v4(), Uuid::new_v4(), bad).await.unwrap_err(), AppError::Validation(_)));
    let mut bad = rent();
    bad.account_code = "NOPE".into();
    assert!(matches!(svc.create(Uuid::new_v4(), Uuid::new_v4(), bad).await.unwrap_err(), AppError::Validation(_)));
}

/// Плановый перевод (в копилку каждый месяц): счёт зачисления вместо категории.
#[tokio::test]
async fn transfer_plan() {
    let (svc, _) = setup();
    let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
    let savings = || PlanInput {
        tx_kind: "TRANSFER".into(),
        category_code: Some("ignored".into()),
        to_account_code: Some("savings".into()),
        ..rent()
    };
    let plan = svc.create(p, u, savings()).await.unwrap();
    assert_eq!((plan.category_code, plan.to_account_code.as_deref()), (None, Some("SAVINGS")));
    assert!(svc.create(p, u, PlanInput { to_account_code: None, ..savings() }).await.is_err(), "нужен счёт зачисления");
    assert!(
        svc.create(p, u, PlanInput { to_account_code: Some("card".into()), ..savings() }).await.is_err(),
        "тот же счёт"
    );
    assert!(
        svc.create(p, u, PlanInput { to_account_code: Some("nope".into()), ..savings() }).await.is_err(),
        "счёт не найден"
    );
    assert!(svc.create(p, u, PlanInput { category_code: None, ..rent() }).await.is_err(), "у расхода нужна категория");
}

#[tokio::test]
async fn inactive_plan_hides_open_occurrences() {
    let (svc, _) = setup();
    let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
    let mut input = rent();
    input.active = false;
    svc.create(p, u, input).await.unwrap();
    assert!(svc.occurrences(p, d(1, 1), d(12, 31), d(10, 9)).await.unwrap().is_empty());
}

#[test]
fn templates_are_translated() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let missing =
        kernel::i18n::missing_keys(&[root.join("templates"), root.join("src/adapters")], Some(crate::i18n::dict));
    assert!(missing.is_empty(), "нет перевода для ключей: {missing:?}");
}

/// ТЗ, раздел 13: чужой проект → 404; удаление плана и пропуск отменяются; проект очищается.
#[tokio::test]
async fn foreign_project_undo_and_purge() {
    let (svc, _) = setup();
    let (mine, other, user) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let plan = svc.create(mine, user, rent()).await.unwrap();
    assert!(matches!(svc.get(other, plan.id).await.unwrap_err(), AppError::NotFound(_)));
    assert!(matches!(svc.update(other, plan.id, rent()).await.unwrap_err(), AppError::NotFound(_)));
    assert!(matches!(svc.delete(other, user, plan.id).await.unwrap_err(), AppError::NotFound(_)));
    assert!(matches!(svc.skip(other, user, plan.id, d(1, 5)).await.unwrap_err(), AppError::NotFound(_)));
    assert!(svc.occurrences(other, d(1, 1), d(12, 31), d(1, 1)).await.unwrap().is_empty());

    svc.skip(mine, user, plan.id, d(2, 5)).await.unwrap();
    svc.delete(mine, user, plan.id).await.unwrap();
    assert!(svc.get(mine, plan.id).await.is_err());
    assert!(matches!(svc.restore(other, plan.id).await.unwrap_err(), AppError::NotFound(_)), "чужая корзина");
    assert!(svc.trashed(other).await.unwrap().is_empty());
    svc.restore(mine, plan.id).await.unwrap();
    let feb = svc.occurrences(mine, d(2, 1), d(2, 28), d(1, 1)).await.unwrap();
    assert_eq!(feb[0].status, "SKIPPED", "пропуски вернулись вместе с планом");

    let second = svc.create(mine, user, rent()).await.unwrap();
    svc.delete(mine, user, second.id).await.unwrap();
    assert_eq!(svc.purge_project(mine).await.unwrap(), 2, "проект очищается вместе с корзиной");
    assert!(svc.list(mine).await.unwrap().is_empty() && svc.trashed(mine).await.unwrap().is_empty());
}

/// Корзина: план пропадает из календаря и списков, но не теряется — оплата, пропуск и «для кого» возвращаются с ним.
#[tokio::test]
async fn trash_keeps_everything_until_restored() {
    for (repo, storage, db) in repos("plan_trash").await {
        eprintln!("хранилище: {repo}");
        let (svc, payments, _) = setup_on(storage);
        let (p, u, by) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let plan = svc.create(p, u, PlanInput { for_person_code: Some("mark".into()), ..rent() }).await.unwrap();
        let other = svc.create(p, u, PlanInput { name: "Свет".into(), ..rent() }).await.unwrap();
        payments.0.lock().unwrap().push(PaidRef {
            plan_id: plan.id,
            plan_date: d(9, 5),
            transaction_id: Uuid::new_v4(),
            amount: Decimal::from(15000),
            currency: "THB".into(),
            paid_on: d(9, 5),
        });
        svc.skip(p, u, plan.id, d(8, 5)).await.unwrap();
        let before = svc.occurrences(p, d(8, 1), d(12, 31), d(10, 9)).await.unwrap().len();

        svc.delete(p, by, plan.id).await.unwrap();
        assert!(matches!(svc.delete(p, by, plan.id).await.unwrap_err(), AppError::NotFound(_)), "уже в корзине");
        assert_eq!(svc.list(p).await.unwrap().iter().map(|x| x.id).collect::<Vec<_>>(), vec![other.id]);
        let left = svc.occurrences(p, d(8, 1), d(12, 31), d(10, 9)).await.unwrap();
        assert!(left.iter().all(|o| o.plan.id == other.id), "в календаре остался план из корзины");
        assert!(!svc.due(p, d(10, 9)).await.unwrap().contains_key(&plan.id));
        assert_eq!(svc.occurrence_kind(p, plan.id, d(10, 5)).await.unwrap(), None, "оплатить план из корзины нельзя");
        assert!(matches!(svc.update(p, plan.id, rent()).await.unwrap_err(), AppError::NotFound(_)));
        assert_eq!(svc.assign(p, &[plan.id, other.id], "anna").await.unwrap(), 1, "план из корзины не отмечается");
        let trash = svc.trashed(p).await.unwrap();
        assert_eq!((trash.len(), trash[0].plan.id, trash[0].deleted_by), (1, plan.id, Some(by)));

        svc.restore(p, plan.id).await.unwrap();
        assert!(matches!(svc.restore(p, plan.id).await.unwrap_err(), AppError::NotFound(_)), "уже возвращён");
        assert!(svc.trashed(p).await.unwrap().is_empty());
        let back = svc.occurrences(p, d(8, 1), d(12, 31), d(10, 9)).await.unwrap();
        assert_eq!(back.len(), before);
        let st: Vec<_> =
            back.iter().filter(|o| o.plan.id == plan.id).take(2).map(|o| (o.date, o.status.as_str())).collect();
        assert_eq!(st, vec![(d(8, 5), "SKIPPED"), (d(9, 5), "PAID")]);
        assert_eq!(svc.get(p, plan.id).await.unwrap().for_person_code.as_deref(), Some("MARK"));
        if let Some(db) = db {
            db.close().await;
        }
    }
}

/// Категорию с планом в корзине менять нельзя так же, как с обычным: вернувшийся план должен остаться верным.
#[tokio::test]
async fn trashed_plan_still_uses_its_category() {
    for (repo, storage, db) in repos("plan_category").await {
        eprintln!("хранилище: {repo}");
        let (svc, _, _) = setup_on(storage);
        let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
        assert!(!svc.uses_category(p, "RENT").await.unwrap());
        let plan = svc.create(p, u, rent()).await.unwrap();
        svc.delete(p, u, plan.id).await.unwrap();
        assert!(svc.uses_category(p, "RENT").await.unwrap());
        assert!(!svc.uses_category(p, "SALARY").await.unwrap());
        assert!(!svc.uses_category(Uuid::new_v4(), "RENT").await.unwrap());
        if let Some(db) = db {
            db.close().await;
        }
    }
}

/// «Для кого» — активный человек проекта; без поля получатель не меняется (старые клиенты API); прежний получатель
/// из архива остаётся.
#[tokio::test]
async fn recipient_rules() {
    for (repo, storage, db) in repos("plan_people").await {
        eprintln!("хранилище: {repo}");
        let (svc, _, people) = setup_on(storage);
        let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
        let with = |who: &str| PlanInput { for_person_code: Some(who.into()), ..rent() };
        assert_eq!(svc.create(p, u, rent()).await.unwrap().for_person_code, None, "по умолчанию — для всех");
        assert!(
            matches!(svc.create(p, u, with("nobody")).await.unwrap_err(), AppError::Validation(m) if m.starts_with("for_person_code"))
        );

        let plan = svc.create(p, u, with("nanny")).await.unwrap();
        assert_eq!(plan.for_person_code.as_deref(), Some("NANNY"));
        people.nanny_archived.store(true, std::sync::atomic::Ordering::Relaxed);
        let kept = svc.update(p, plan.id, PlanInput { amount: Decimal::ONE, ..rent() }).await.unwrap();
        assert_eq!(kept.for_person_code.as_deref(), Some("NANNY"), "поле не передали — получатель прежний");
        assert!(svc.update(p, plan.id, with("nanny")).await.is_ok(), "прежний получатель остаётся и из архива");
        assert!(svc.create(p, u, with("nanny")).await.is_err(), "новый план — только для активного человека");
        assert_eq!(svc.update(p, plan.id, with("all")).await.unwrap().for_person_code, None);

        let ids: Vec<Uuid> = svc.list(p).await.unwrap().iter().map(|x| x.id).collect();
        assert!(svc.assign(p, &ids, "nanny").await.is_err());
        assert_eq!(svc.assign(Uuid::new_v4(), &ids, "mark").await.unwrap(), 0, "чужой проект");
        assert_eq!(svc.assign(p, &ids, "mark").await.unwrap(), 2);
        assert!(svc.list(p).await.unwrap().iter().all(|x| x.for_person_code.as_deref() == Some("MARK")));
        assert_eq!(svc.assign(p, &ids[..1], "all").await.unwrap(), 1);
        assert_eq!(svc.get(p, ids[0]).await.unwrap().for_person_code, None);
        assert_eq!(svc.get(p, ids[1]).await.unwrap().for_person_code.as_deref(), Some("MARK"));
        if let Some(db) = db {
            db.close().await;
        }
    }
}

/// Продолжение серии после смены правила дат — для того же человека.
#[tokio::test]
async fn series_keeps_recipient() {
    let (svc, _) = setup();
    let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
    let plan = svc.create(p, u, PlanInput { for_person_code: Some("ANNA".into()), ..rent() }).await.unwrap();
    let next = svc.update_on(p, plan.id, PlanInput { start_on: d(1, 10), ..rent() }, d(10, 19)).await.unwrap();
    assert_ne!(next.id, plan.id);
    assert_eq!(next.for_person_code.as_deref(), Some("ANNA"));
}

/// Сроки в списке планов: оплата и пропуск сдвигают дату, остановленный план срока не имеет.
#[tokio::test]
async fn due_dates_follow_payments_and_skips() {
    let (svc, payments) = setup();
    let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
    let plan = svc.create(p, u, rent()).await.unwrap();
    let paused = svc.create(p, u, PlanInput { active: false, ..rent() }).await.unwrap();
    assert_eq!(svc.due(p, d(10, 9)).await.unwrap().get(&plan.id), Some(&Due::Overdue(d(10, 5))));
    svc.skip(p, u, plan.id, d(10, 5)).await.unwrap();
    assert_eq!(svc.due(p, d(10, 9)).await.unwrap().get(&plan.id), Some(&Due::Next(d(11, 5))));
    payments.0.lock().unwrap().push(PaidRef {
        plan_id: plan.id,
        plan_date: d(11, 5),
        transaction_id: Uuid::new_v4(),
        amount: Decimal::ONE,
        currency: "THB".into(),
        paid_on: d(10, 9),
    });
    let due = svc.due(p, d(10, 9)).await.unwrap();
    assert_eq!((due.get(&plan.id), due.get(&paused.id)), (Some(&Due::Next(d(12, 5))), None));
}

/// Ц4: «Электричество» с 16.10 оплачено 16.10; 19.10 дату начала поменяли на 01.10. Оплата 16.10 остаётся
/// в календаре (у прежнего плана), 01.10 не становится «просроченным», продолжение серии — с 01.11.
#[tokio::test]
async fn rule_change_keeps_payment_history() {
    let (svc, payments) = setup();
    let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
    let plan =
        svc.create(p, u, PlanInput { start_on: d(10, 16), amount: Decimal::from(2000), ..rent() }).await.unwrap();
    payments.0.lock().unwrap().push(PaidRef {
        plan_id: plan.id,
        plan_date: d(10, 16),
        transaction_id: Uuid::new_v4(),
        amount: Decimal::from_str("1539.87").unwrap(),
        currency: "THB".into(),
        paid_on: d(10, 17),
    });
    let next = svc
        .update_on(p, plan.id, PlanInput { start_on: d(10, 1), amount: Decimal::from(2000), ..rent() }, d(10, 19))
        .await
        .unwrap();
    let occ = svc.occurrences(p, d(10, 1), d(11, 30), d(10, 19)).await.unwrap();
    let st: Vec<_> = occ.iter().map(|o| (o.date, o.status.as_str(), o.plan.id)).collect();
    assert_eq!(st, vec![(d(10, 16), "PAID", plan.id), (d(11, 1), "EXPECTED", next.id)], "история оплат потерялась");
    let old = svc.get(p, plan.id).await.unwrap();
    assert_eq!(
        (old.end_on, next.series_id, next.start_on, next.effective_from),
        (Some(d(10, 18)), plan.id, d(10, 1), Some(d(10, 19)))
    );
    // Сумма меняется на месте — это не смена правила дат.
    let same = svc
        .update_on(p, next.id, PlanInput { start_on: d(10, 1), amount: Decimal::from(1600), ..rent() }, d(10, 19))
        .await
        .unwrap();
    assert_eq!((same.id, same.amount), (next.id, Decimal::from(1600)));
}

/// Ц4: оплаченное заранее остаётся у прежнего плана; без прошлых вхождений правило меняется на месте;
/// разовый платёж, перенесённый в прошлое, — ошибка, а не «пустой» план.
#[tokio::test]
async fn rule_change_edge_cases() {
    let (svc, payments) = setup();
    let (p, u) = (Uuid::new_v4(), Uuid::new_v4());
    let plan = svc.create(p, u, PlanInput { start_on: d(9, 5), ..rent() }).await.unwrap();
    payments.0.lock().unwrap().push(PaidRef {
        plan_id: plan.id,
        plan_date: d(11, 5),
        transaction_id: Uuid::new_v4(),
        amount: Decimal::from(15000),
        currency: "THB".into(),
        paid_on: d(10, 19),
    });
    let next = svc.update_on(p, plan.id, PlanInput { start_on: d(9, 10), ..rent() }, d(10, 19)).await.unwrap();
    assert_eq!(
        svc.get(p, plan.id).await.unwrap().end_on,
        Some(d(11, 5)),
        "ноябрь оплачен заранее — он у прежнего плана"
    );
    // Новое правило не знает, что 05.11 был «ноябрьским» платежом: 10.11 тоже ожидается (можно пропустить).
    assert_eq!(
        svc.occurrences(p, d(11, 1), d(12, 31), d(10, 19)).await.unwrap().iter().map(|o| o.date).collect::<Vec<_>>(),
        vec![d(11, 5), d(11, 10), d(12, 10)]
    );
    assert_eq!(next.effective_from, Some(d(11, 6)));
    // Будущий план: прошлых вхождений нет — правка на месте.
    let future = svc.create(p, u, PlanInput { start_on: d(12, 16), ..rent() }).await.unwrap();
    let moved = svc.update_on(p, future.id, PlanInput { start_on: d(11, 16), ..rent() }, d(10, 19)).await.unwrap();
    assert_eq!((moved.id, moved.start_on, moved.effective_from), (future.id, d(11, 16), None));
    // Разовый платёж в прошлом: у нового правила нет дат после вчера.
    let once = svc.create(p, u, PlanInput { recurrence: "ONCE".into(), start_on: d(10, 16), ..rent() }).await.unwrap();
    let err = svc
        .update_on(p, once.id, PlanInput { recurrence: "ONCE".into(), start_on: d(10, 15), ..rent() }, d(10, 19))
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(m) if m.starts_with("start_on")));
}
