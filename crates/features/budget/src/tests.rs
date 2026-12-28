//! Тест use case «Бюджет»: фейковые источники, пересчёт валют, фильтр по участнику.

use std::str::FromStr;
use std::sync::Arc;

use chrono::NaiveDate;
use kernel::error::AppResult;
use kernel::i18n::Lang;
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::domain::{LimitRule, Node, Period, View};
use crate::ports::*;
use crate::service::BudgetService;

fn d(m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, day).unwrap()
}
fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

struct Fake {
    me: Uuid,
    partner: Uuid,
}

/// Проект, в котором у фейковых источников есть данные (остальные проекты пусты).
const P: Uuid = Uuid::nil();

#[async_trait::async_trait]
impl CategoriesSource for Fake {
    async fn nodes(&self, p: Uuid, _: Lang) -> AppResult<Vec<Node>> {
        if p != P {
            return Ok(vec![]);
        }
        let n = |c: &str, p: Option<&str>, k: &str, depth| Node {
            code: c.into(),
            parent_code: p.map(Into::into),
            kind: k.into(),
            title: c.into(),
            depth,
            archived: false,
        };
        Ok(vec![n("FOOD", None, "EXPENSE", 0), n("CAFE", Some("FOOD"), "EXPENSE", 1), n("SALARY", None, "INCOME", 0)])
    }
}

#[async_trait::async_trait]
impl FactsSource for Fake {
    async fn lines(&self, p: Uuid, _: NaiveDate, _: NaiveDate) -> AppResult<Vec<FactRec>> {
        if p != P {
            return Ok(vec![]);
        }
        let f = |cur: &str, k: &str, c: &str, a: &str, who| FactRec {
            date: d(10, 3),
            currency: cur.into(),
            kind: k.into(),
            category_code: c.into(),
            amount: dec(a),
            created_by: who,
        };
        Ok(vec![
            f("THB", "EXPENSE", "CAFE", "300", self.me),
            f("USD", "EXPENSE", "FOOD", "10", self.partner),
            f("THB", "INCOME", "SALARY", "50000", self.me),
        ])
    }
    async fn balances(&self, p: Uuid, _: NaiveDate) -> AppResult<Vec<(String, Decimal)>> {
        if p != P {
            return Ok(vec![]);
        }
        // начальный остаток 1000 + 50000 − 300 − перевод 3300 на USD-карту; USD: +100 − 10
        Ok(vec![("CARD".into(), dec("47400")), ("USD_CARD".into(), dec("90"))])
    }
    async fn exchange(&self, p: Uuid, _: NaiveDate, _: NaiveDate) -> AppResult<Vec<ExchangeRec>> {
        if p != P {
            return Ok(vec![]);
        }
        // Обмен 3 400 ฿ → 100 $: по справочнику 100 $ = 3 300 ฿, потеряно 100 ฿.
        let x = |cur: &str, a: &str| ExchangeRec {
            transaction_id: Uuid::nil(),
            date: d(10, 3),
            currency: cur.into(),
            amount: dec(a),
            created_by: self.me,
        };
        Ok(vec![x("THB", "3400"), x("USD", "-100")])
    }
}

#[async_trait::async_trait]
impl PlansSource for Fake {
    async fn open(&self, p: Uuid, _: NaiveDate, _: NaiveDate, _: NaiveDate, _: Lang) -> AppResult<Vec<PlannedRec>> {
        if p != P {
            return Ok(vec![]);
        }
        let plan = |kind: &str, cat: Option<&str>, amount: &str| PlannedRec {
            plan_id: Uuid::nil(),
            date: d(10, 20),
            kind: kind.into(),
            account_code: "CARD".into(),
            category_code: cat.map(Into::into),
            to_account_code: (kind == "TRANSFER").then(|| "USD_CARD".into()),
            amount: dec(amount),
            currency: None,
            title: "x".into(),
            status: "EXPECTED".into(),
        };
        Ok(vec![plan("EXPENSE", Some("FOOD"), "1000"), plan("TRANSFER", None, "5000")])
    }
}

#[async_trait::async_trait]
impl LimitsSource for Fake {
    async fn rules(&self, p: Uuid) -> AppResult<Vec<LimitRule>> {
        if p != P {
            return Ok(vec![]);
        }
        Ok(vec![LimitRule {
            category_code: "FOOD".into(),
            period: View::Month,
            amount: Some(dec("2000")),
            valid_from: d(1, 1),
        }])
    }
}

#[async_trait::async_trait]
impl AccountsSource for Fake {
    async fn all(&self, p: Uuid, _: Lang) -> AppResult<Vec<AccountRec>> {
        if p != P {
            return Ok(vec![]);
        }
        Ok(vec![
            AccountRec {
                code: "CARD".into(),
                title: "Card".into(),
                currency: "THB".into(),
                archived: false,
                savings: false,
            },
            AccountRec {
                code: "USD_CARD".into(),
                title: "USD".into(),
                currency: "USD".into(),
                archived: false,
                savings: false,
            },
        ])
    }
    async fn has_opening(&self, _: Uuid, _: &str) -> AppResult<bool> {
        Ok(false)
    }
}

#[async_trait::async_trait]
impl RatesSource for Fake {
    async fn all(&self, p: Uuid) -> AppResult<Vec<(String, NaiveDate, Decimal)>> {
        if p != P {
            return Ok(vec![]);
        }
        Ok(vec![("USD".into(), d(10, 1), dec("33"))])
    }
}

fn service(f: Arc<Fake>) -> BudgetService {
    BudgetService::new(Deps {
        categories: f.clone(),
        facts: f.clone(),
        plans: f.clone(),
        limits: f.clone(),
        accounts: f.clone(),
        rates: f,
    })
}

#[tokio::test]
async fn report_converts_currency_and_rolls_up() {
    let fake = Arc::new(Fake { me: Uuid::new_v4(), partner: Uuid::new_v4() });
    let svc = service(fake.clone());
    let period = Period::containing(View::Month, d(10, 9));
    let r = svc.report(Uuid::nil(), "THB", period, Lang::Ru, None, d(10, 9)).await.unwrap();
    // 300 THB + 10 USD × 33 = 630 факт, план 1000 → прогноз 1630 из 2000
    let food = r.expenses.iter().find(|x| x.code == "FOOD").unwrap();
    assert_eq!((food.fact, food.planned, food.forecast), (dec("630"), dec("1000"), dec("1630")));
    assert_eq!(food.available, Some(dec("370")));
    assert_eq!(r.income_fact, dec("50000"));
    assert_eq!((r.accounts[0].balance, r.accounts[1].balance), (dec("47400"), dec("90")), "остатки — суммы проводок");
    // Прогноз: CARD − 1 000 (расход) − 5 000 (перевод); USD_CARD + 5 000 ฿ / 33 = 151,52 $.
    assert_eq!(
        (r.accounts[0].forecast, r.accounts[1].forecast),
        (dec("41400"), dec("241.52")),
        "прогноз остатков — с планами"
    );
    assert_eq!(r.net_fact(), dec("49370"), "итог по факту — без планов");
    assert_eq!(r.expense_planned, dec("1000"), "плановый перевод не входит в расходы");
    assert_eq!(r.upcoming.len(), 2, "но виден в «Предстоящих»");
    assert_eq!(r.fx_result, dec("-100"), "курсовая разница — отдельно от расходов");
    assert_eq!(r.expense_fact, dec("630"));
    assert!(r.missing_rates.is_empty());
    // фильтр по участнику: факт только мои 300
    let mine = svc.report(Uuid::nil(), "THB", period, Lang::Ru, Some(fake.me), d(10, 9)).await.unwrap();
    assert_eq!(mine.expense_fact, dec("300"));
}

#[test]
fn templates_are_translated() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let missing =
        kernel::i18n::missing_keys(&[root.join("templates"), root.join("src/adapters")], Some(crate::i18n::dict));
    assert!(missing.is_empty(), "нет перевода для ключей: {missing:?}");
}

/// ТЗ, раздел 13: отчёт строится только из данных своего проекта.
#[tokio::test]
async fn foreign_project_sees_empty_budget() {
    let fake = Arc::new(Fake { me: Uuid::new_v4(), partner: Uuid::new_v4() });
    let svc = service(fake);
    let period = Period::containing(View::Month, d(10, 9));
    let other = svc.report(Uuid::new_v4(), "THB", period, Lang::Ru, None, d(10, 9)).await.unwrap();
    assert!(other.expenses.is_empty() && other.accounts.is_empty() && other.upcoming.is_empty());
    assert_eq!(other.expense_fact, Decimal::ZERO);
}

/// Остатки лимитов за месяц и курсы — для предупреждения в форме быстрого расхода.
#[tokio::test]
async fn month_limits_and_rates_for_quick_expense() {
    let fake = Arc::new(Fake { me: Uuid::new_v4(), partner: Uuid::new_v4() });
    let svc = service(fake);
    let limits = svc.month_limits(P, "THB", d(10, 9), Lang::Ru).await.unwrap();
    let cafe = limits.iter().find(|l| l.code == "CAFE").unwrap();
    assert_eq!(cafe.available, Some(dec("370")), "у «Кафе» своего лимита нет — доступно по «Еде»");
    assert_eq!(svc.rates_on(P, "THB", d(10, 9)).await.unwrap(), vec![("USD".to_string(), dec("33"))]);
}

/// Ц3: курса USD нет — 10 $ не входят в расходы как 10 ฿, а видны в строке «Еда» отдельно; прогноз остатка
/// USD-карты не растёт на плановый перевод, сумму которого не пересчитать.
struct NoRates;

#[async_trait::async_trait]
impl RatesSource for NoRates {
    async fn all(&self, _: Uuid) -> AppResult<Vec<(String, NaiveDate, Decimal)>> {
        Ok(vec![])
    }
}

#[tokio::test]
async fn amount_without_rate_is_not_summed() {
    let f = Arc::new(Fake { me: Uuid::new_v4(), partner: Uuid::new_v4() });
    let svc = BudgetService::new(Deps {
        categories: f.clone(),
        facts: f.clone(),
        plans: f.clone(),
        limits: f.clone(),
        accounts: f.clone(),
        rates: Arc::new(NoRates),
    });
    let r = svc.report(P, "THB", Period::containing(View::Month, d(10, 9)), Lang::Ru, None, d(10, 9)).await.unwrap();
    assert_eq!(r.missing_rates, vec!["USD".to_string()]);
    assert_eq!(r.expense_fact, dec("300"), "10 $ без курса сложены с батами 1:1");
    let food = r.expenses.iter().find(|x| x.code == "FOOD").unwrap();
    assert_eq!((food.fact, food.no_rate.clone()), (dec("300"), vec![("USD".to_string(), dec("10"))]));
    assert!(r.expenses.iter().find(|x| x.code == "CAFE").unwrap().no_rate.is_empty(), "10 $ — на «Еде», не на «Кафе»");
    assert_eq!(r.fx_result, Decimal::ZERO, "обмен без курса не даёт курсовой разницы");
    assert_eq!(r.accounts[1].forecast, dec("90"), "сколько долларов придёт по плановому переводу — неизвестно");
}

// ---------------------------------------------------------------- «Главное»

/// Источники с датами: операции и планы отбираются по запрошенному периоду, как в базе.
struct Dated {
    /// (дата, вид, валюта, сумма) — на категорию FOOD или SALARY.
    lines: Vec<(NaiveDate, &'static str, &'static str, &'static str)>,
    plans: Vec<(NaiveDate, &'static str, &'static str, &'static str)>,
    /// (счёт, валюта, накопления, остаток, задан ли начальный остаток)
    accounts: Vec<(&'static str, &'static str, bool, &'static str, bool)>,
}

#[async_trait::async_trait]
impl FactsSource for Dated {
    async fn lines(&self, _: Uuid, from: NaiveDate, to: NaiveDate) -> AppResult<Vec<FactRec>> {
        Ok(self
            .lines
            .iter()
            .filter(|l| l.0 >= from && l.0 <= to)
            .map(|(date, kind, cur, a)| FactRec {
                date: *date,
                currency: (*cur).into(),
                kind: (*kind).into(),
                category_code: if *kind == "EXPENSE" { "FOOD" } else { "SALARY" }.into(),
                amount: dec(a),
                created_by: Uuid::nil(),
            })
            .collect())
    }
    async fn balances(&self, _: Uuid, _: NaiveDate) -> AppResult<Vec<(String, Decimal)>> {
        Ok(self.accounts.iter().map(|a| (a.0.to_string(), dec(a.3))).collect())
    }
    async fn exchange(&self, _: Uuid, _: NaiveDate, _: NaiveDate) -> AppResult<Vec<ExchangeRec>> {
        Ok(vec![])
    }
}

#[async_trait::async_trait]
impl PlansSource for Dated {
    async fn open(&self, _: Uuid, from: NaiveDate, to: NaiveDate, _: NaiveDate, _: Lang) -> AppResult<Vec<PlannedRec>> {
        Ok(self
            .plans
            .iter()
            .filter(|p| p.0 >= from && p.0 <= to)
            .map(|(date, kind, account, a)| PlannedRec {
                plan_id: Uuid::nil(),
                date: *date,
                kind: (*kind).into(),
                account_code: (*account).into(),
                category_code: Some(if *kind == "EXPENSE" { "FOOD" } else { "SALARY" }.into()),
                to_account_code: None,
                amount: dec(a),
                currency: None,
                title: "x".into(),
                status: "EXPECTED".into(),
            })
            .collect())
    }
}

#[async_trait::async_trait]
impl AccountsSource for Dated {
    async fn all(&self, _: Uuid, _: Lang) -> AppResult<Vec<AccountRec>> {
        Ok(self
            .accounts
            .iter()
            .map(|a| AccountRec {
                code: a.0.into(),
                title: a.0.into(),
                currency: a.1.into(),
                archived: false,
                savings: a.2,
            })
            .collect())
    }
    async fn has_opening(&self, _: Uuid, code: &str) -> AppResult<bool> {
        Ok(self.accounts.iter().any(|a| a.0 == code && a.4))
    }
}

async fn overview(src: Dated, date: NaiveDate, today: NaiveDate) -> crate::service::Overview {
    let base = Arc::new(Fake { me: Uuid::nil(), partner: Uuid::nil() });
    let src = Arc::new(src);
    let svc = BudgetService::new(Deps {
        categories: base.clone(),
        facts: src.clone(),
        plans: src.clone(),
        limits: base.clone(),
        accounts: src,
        rates: base,
    });
    svc.overview(P, "THB", date, Lang::Ru, today).await.unwrap()
}

#[tokio::test]
async fn overview_of_current_month() {
    let src = Dated {
        lines: vec![
            (d(9, 5), "EXPENSE", "THB", "500"),
            (d(9, 25), "EXPENSE", "THB", "900"),
            (d(10, 3), "EXPENSE", "THB", "200"),
            (d(10, 4), "EXPENSE", "USD", "10"),
            (d(10, 5), "INCOME", "THB", "9000"),
        ],
        plans: vec![
            (d(8, 30), "EXPENSE", "CARD", "77"),
            (d(9, 28), "EXPENSE", "CARD", "100"),
            (d(10, 10), "EXPENSE", "CARD", "50"),
            (d(10, 20), "EXPENSE", "USD", "10"),
            (d(10, 31), "INCOME", "CARD", "9000"),
            (d(11, 1), "EXPENSE", "CARD", "5000"),
        ],
        accounts: vec![
            ("CARD", "THB", false, "1000", false),
            ("USD", "USD", false, "20", false),
            ("SAVE", "THB", true, "7000", false),
        ],
    };
    let o = overview(src, d(12, 1), d(10, 18)).await;
    assert_eq!(o.report.period.from, d(10, 1), "будущий месяц заменён текущим");
    let f = o.free.unwrap();
    // 1 000 + 20 × 33 = 1 660; ждут 100 (сентябрь) + 50 + 10 × 33 = 480; август и ноябрь не входят.
    assert_eq!((f.on_accounts, f.to_pay, f.free), (dec("1660"), dec("480"), dec("1180")));
    assert_eq!((f.savings, f.income_total), (dec("7000"), dec("9000")));
    assert_eq!(o.overdue.iter().map(|p| p.date).collect::<Vec<_>>(), vec![d(9, 28), d(10, 10)]);
    assert_eq!(o.upcoming.iter().map(|p| (p.date, p.amount)).collect::<Vec<_>>(), vec![(d(10, 20), dec("330"))]);
    assert_eq!(o.pace, Some((dec("530"), dec("500"), d(9, 18))), "сравнение — к тому же дню, а не со всем сентябрём");
    assert!(!o.start.fresh() && o.start.plan && o.missing_rates.is_empty());
}

#[tokio::test]
async fn overview_of_past_month_has_no_free_money() {
    let src = Dated {
        lines: vec![(d(9, 5), "EXPENSE", "THB", "500"), (d(9, 6), "INCOME", "THB", "800")],
        plans: vec![(d(9, 28), "EXPENSE", "CARD", "100")],
        accounts: vec![("CARD", "THB", false, "1000", true)],
    };
    let o = overview(src, d(9, 1), d(10, 18)).await;
    assert!(o.free.is_none() && o.pace.is_none() && o.upcoming.is_empty());
    assert_eq!((o.report.net_fact(), o.overdue.len()), (dec("300"), 1));
}

/// Новичок: трата записана, а остаток не указан — минус на счёте не выдаётся за нехватку денег.
#[tokio::test]
async fn overview_asks_for_balance_first() {
    let src = |opening| Dated {
        lines: vec![(d(10, 3), "EXPENSE", "THB", "40")],
        plans: vec![],
        accounts: vec![("CASH", "THB", false, "-40", opening)],
    };
    let o = overview(src(false), d(10, 18), d(10, 18)).await;
    assert_eq!((o.start.balance, o.start.expense, o.start.plan), (false, true, false));
    assert!(o.start.fresh());
    let o = overview(src(true), d(10, 18), d(10, 18)).await;
    assert!(!o.start.fresh(), "остаток указан — минус настоящий");
    assert_eq!(o.free.unwrap().free, dec("-40"));
}

/// Учёт ведут давно, остаток не указывали, в этом месяце трат нет: цифры не прячутся за подсказками.
#[tokio::test]
async fn overview_of_old_budget_without_opening() {
    let src = Dated {
        lines: vec![(d(8, 1), "INCOME", "THB", "5000"), (d(8, 9), "EXPENSE", "THB", "5040")],
        plans: vec![],
        accounts: vec![("CASH", "THB", false, "-40", false)],
    };
    let o = overview(src, d(10, 18), d(10, 18)).await;
    assert!(!o.start.fresh());
    assert_eq!(o.free.unwrap().free, dec("-40"));
}
