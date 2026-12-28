//! «Главное» на «Обзоре»: сколько ещё можно потратить до конца месяца. Чистый расчёт, без ввода-вывода.
//!
//! Свободно = деньги на повседневных счетах сегодня − то, что ещё ждёт оплаты до конца месяца:
//! - счета «Накопления» не считаются, а плановый перевод на них — такая же трата свободных денег, как расход;
//! - ожидаемый доход не входит, пока не пришёл: он показан отдельной строкой;
//! - просроченный платёж ждёт оплаты, даже если его дата в прошлом месяце;
//! - суммы без курса к базовой валюте не складываются 1:1, а называются отдельно (`missing`);
//! - операции, записанные будущей датой, уменьшают «свободно» сразу (`ahead`), доходы будущей датой — нет.

use std::collections::{BTreeSet, HashMap};

use chrono::{Datelike, Days, NaiveDate};
use rust_decimal::{Decimal, RoundingStrategy};

use crate::domain::rate_on;
use crate::ports::PlannedRec;

/// Счёт и его остаток в валюте счёта на сегодня и на конец месяца (с операциями будущей датой).
#[derive(Debug, Clone)]
pub struct Holding {
    pub code: String,
    pub title: String,
    pub currency: String,
    pub savings: bool,
    pub balance: Decimal,
    pub balance_end: Decimal,
}

/// Повседневный счёт в расчёте: остаток в своей валюте и в базовой (`None` — нет курса).
#[derive(Debug, Clone, PartialEq)]
pub struct FreeAccount {
    pub title: String,
    pub currency: String,
    pub balance: Decimal,
    pub base: Option<Decimal>,
}

/// Расчёт «Свободно» (суммы — в базовой валюте).
#[derive(Debug, Clone)]
pub struct Free {
    pub accounts: Vec<FreeAccount>,
    pub on_accounts: Decimal,
    /// Нерешённые плановые расходы и переводы в накопления, по дате; `currency` задана, если курса нет.
    pub waiting: Vec<PlannedRec>,
    /// Уже записанные операции будущей датой: деньги на счёте ещё есть, но потрачены.
    pub ahead: Decimal,
    /// Всё, что ждёт оплаты: `waiting` + `ahead`.
    pub to_pay: Decimal,
    pub free: Decimal,
    /// Остаток накоплений: в `free` не входит.
    pub savings: Decimal,
    /// Ожидаемые поступления: в `free` не входят.
    pub income: Vec<PlannedRec>,
    pub income_total: Decimal,
    /// Дней до конца месяца, считая сегодня.
    pub days_left: i64,
    /// Валюты без курса: эти суммы в расчёт не вошли.
    pub missing: Vec<String>,
}

impl Free {
    /// Сколько выходит на день, округлено вниз до двух значащих цифр: 1 314 → 1 300, 835 → 830.
    pub fn per_day(&self) -> Decimal {
        let day = (self.free.max(Decimal::ZERO) / Decimal::from(self.days_left.max(1))).floor();
        let mut step = Decimal::ONE;
        while day / step >= Decimal::ONE_HUNDRED {
            step *= Decimal::TEN;
        }
        (day / step).floor() * step
    }
}

/// Посчитать «Свободно». `open` — нерешённые вхождения планов по конец месяца, `income_ahead` — доходы,
/// записанные будущей датой (в базовой валюте).
pub fn free_money(
    holdings: &[Holding],
    open: &[PlannedRec],
    income_ahead: Decimal,
    rates: &[(String, NaiveDate, Decimal)],
    base: &str,
    today: NaiveDate,
    month_end: NaiveDate,
) -> Free {
    let mut missing = BTreeSet::new();
    let mut to_base = |currency: &str, amount: Decimal, date: NaiveDate| -> Option<Decimal> {
        if currency == base || amount.is_zero() {
            return Some(amount.round_dp(2));
        }
        let rate = rate_on(rates, currency, base, date);
        if rate.is_none() {
            missing.insert(currency.to_string());
        }
        rate.map(|r| (amount * r).round_dp(2))
    };

    let (mut accounts, mut on_accounts, mut savings, mut delta) =
        (Vec::new(), Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
    for h in holdings {
        let now = to_base(&h.currency, h.balance, today);
        if h.savings {
            savings += now.unwrap_or_default();
            continue;
        }
        on_accounts += now.unwrap_or_default();
        delta += to_base(&h.currency, h.balance_end - h.balance, today).unwrap_or_default();
        accounts.push(FreeAccount {
            title: h.title.clone(),
            currency: h.currency.clone(),
            balance: h.balance,
            base: now,
        });
    }
    // Изменение остатков будущими операциями = доходы − траты; доходы не считаем, пока не пришли.
    let ahead = (income_ahead - delta).max(Decimal::ZERO);

    let by_code: HashMap<&str, &Holding> = holdings.iter().map(|h| (h.code.as_str(), h)).collect();
    let is_savings = |code: &str| by_code.get(code).is_some_and(|h| h.savings);
    let (mut waiting, mut waiting_total) = (Vec::new(), Decimal::ZERO);
    let (mut income, mut income_total) = (Vec::new(), Decimal::ZERO);
    for p in open {
        let from_savings = is_savings(&p.account_code);
        let to_savings = p.to_account_code.as_deref().is_some_and(is_savings);
        let (list, total) = match p.kind.as_str() {
            "EXPENSE" if !from_savings => (&mut waiting, &mut waiting_total),
            "TRANSFER" if !from_savings && to_savings => (&mut waiting, &mut waiting_total),
            "INCOME" if !from_savings => (&mut income, &mut income_total),
            "TRANSFER" if from_savings && !to_savings => (&mut income, &mut income_total),
            // Перевод между своими повседневными счетами и движение внутри накоплений «свободно» не меняют.
            _ => continue,
        };
        let currency = by_code.get(p.account_code.as_str()).map_or(base, |h| h.currency.as_str());
        let mut item = p.clone();
        match to_base(currency, p.amount, p.date) {
            Some(a) => {
                *total += a;
                (item.amount, item.currency) = (a, None);
            }
            None => item.currency = Some(currency.to_string()),
        }
        list.push(item);
    }
    waiting.sort_by_key(|p| p.date);
    income.sort_by_key(|p| p.date);

    let to_pay = waiting_total + ahead;
    Free {
        accounts,
        on_accounts,
        waiting,
        ahead,
        to_pay,
        free: on_accounts - to_pay,
        savings,
        income,
        income_total,
        days_left: (month_end - today).num_days() + 1,
        missing: missing.into_iter().collect(),
    }
}

/// Целые единицы для крупной цифры: вниз, чтобы не обещать лишнего (99,90 → 99; −3,20 → −4).
pub fn whole_down(v: Decimal) -> Decimal {
    v.floor()
}

/// Целые единицы для остальных сумм: обычное округление.
pub fn whole(v: Decimal) -> Decimal {
    v.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
}

/// Тот же день прошлого месяца; если такого числа нет — последний день (31.03 → 28.02).
pub fn same_day_last_month(d: NaiveDate) -> NaiveDate {
    let last = d.with_day(1).unwrap_or(d) - Days::new(1);
    last.with_day(d.day().min(last.day())).unwrap_or(last)
}

/// Что новичок уже сделал: до первых двух шагов вместо цифр — подсказки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start {
    /// Известно, сколько денег на счетах.
    pub balance: bool,
    /// Записана хотя бы одна трата.
    pub expense: bool,
    /// Есть регулярный платёж или доход.
    pub plan: bool,
}

impl Start {
    /// Показывать «Три шага»: без остатка и первой траты главное число ничего не значит.
    pub fn fresh(&self) -> bool {
        !(self.balance && self.expense)
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use uuid::Uuid;

    use super::*;

    fn d(m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, m, day).unwrap()
    }
    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }
    fn acc(code: &str, currency: &str, savings: bool, balance: &str) -> Holding {
        Holding {
            code: code.into(),
            title: code.into(),
            currency: currency.into(),
            savings,
            balance: dec(balance),
            balance_end: dec(balance),
        }
    }
    fn plan(kind: &str, from: &str, to: Option<&str>, date: NaiveDate, amount: &str) -> PlannedRec {
        PlannedRec {
            plan_id: Uuid::nil(),
            date,
            kind: kind.into(),
            account_code: from.into(),
            category_code: None,
            to_account_code: to.map(Into::into),
            amount: dec(amount),
            currency: None,
            title: "x".into(),
            status: "EXPECTED".into(),
        }
    }
    fn calc(h: &[Holding], open: &[PlannedRec], rates: &[(String, NaiveDate, Decimal)]) -> Free {
        free_money(h, open, Decimal::ZERO, rates, "THB", d(1, 18), d(1, 31))
    }

    /// Пример согласованного макета: на счетах 42 000, ждут 23 600, свободно 18 400, около 1 300 в день.
    #[test]
    fn free_is_money_minus_what_waits() {
        let h =
            [acc("CARD", "THB", false, "35500"), acc("CASH", "THB", false, "6500"), acc("SAVE", "THB", true, "60000")];
        let open = [
            plan("EXPENSE", "CARD", None, d(1, 20), "9500"),
            plan("EXPENSE", "CARD", None, d(1, 22), "2100"),
            plan("EXPENSE", "CARD", None, d(1, 25), "1900"),
            plan("TRANSFER", "CARD", Some("SAVE"), d(1, 28), "5000"),
            plan("EXPENSE", "CARD", None, d(1, 30), "4500"),
            plan("INCOME", "CARD", None, d(1, 31), "30000"),
            plan("EXPENSE", "CARD", None, d(1, 15), "600"),
        ];
        let f = calc(&h, &open, &[]);
        assert_eq!((f.on_accounts, f.to_pay, f.free), (dec("42000"), dec("23600"), dec("18400")));
        assert_eq!((f.days_left, f.per_day()), (14, dec("1300")));
        assert_eq!((f.savings, f.income_total), (dec("60000"), dec("30000")), "показаны рядом, но не входят");
        assert_eq!(f.waiting[0].date, d(1, 15), "просроченный платёж ждёт оплаты первым");
        assert!(f.missing.is_empty());
    }

    #[test]
    fn overdue_from_last_month_still_waits() {
        let f = calc(
            &[acc("CARD", "THB", false, "1000")],
            &[plan("EXPENSE", "CARD", None, d(1, 1) - Days::new(2), "700")],
            &[],
        );
        assert_eq!(f.free, dec("300"));
    }

    #[test]
    fn savings_do_not_mix_with_daily_money() {
        let h = [acc("CARD", "THB", false, "1000"), acc("CASH", "THB", false, "0"), acc("SAVE", "THB", true, "9000")];
        let open = [
            plan("EXPENSE", "SAVE", None, d(1, 20), "400"),
            plan("TRANSFER", "CARD", Some("CASH"), d(1, 20), "500"),
            plan("TRANSFER", "SAVE", Some("CARD"), d(1, 20), "300"),
            plan("INCOME", "SAVE", None, d(1, 20), "50"),
        ];
        let f = calc(&h, &open, &[]);
        assert_eq!((f.free, f.to_pay), (dec("1000"), Decimal::ZERO));
        assert_eq!(f.income_total, dec("300"), "снятие с накоплений — ожидаемое поступление");
    }

    #[test]
    fn currencies_are_converted_and_missing_rate_is_named() {
        let h = [
            acc("CARD", "THB", false, "1000"),
            acc("USD", "USD", false, "100"),
            acc("EUR", "EUR", false, "50"),
            acc("OLD", "GBP", false, "0"),
        ];
        let open = [plan("EXPENSE", "USD", None, d(1, 20), "10"), plan("EXPENSE", "EUR", None, d(1, 21), "5")];
        let f = calc(&h, &open, &[("USD".into(), d(1, 1), dec("33"))]);
        assert_eq!((f.on_accounts, f.to_pay, f.free), (dec("4300"), dec("330"), dec("3970")), "евро не сложены 1:1");
        assert_eq!(f.missing, vec!["EUR".to_string()], "пустой счёт в фунтах курса не требует");
        assert_eq!(f.accounts[2].base, None);
        assert_eq!((f.waiting[1].amount, f.waiting[1].currency.as_deref()), (dec("5"), Some("EUR")));
    }

    #[test]
    fn shortage_is_negative_and_gives_no_daily_sum() {
        let f = calc(&[acc("CARD", "THB", false, "20400")], &[plan("EXPENSE", "CARD", None, d(1, 20), "23600")], &[]);
        assert_eq!((f.free, f.per_day()), (dec("-3200"), Decimal::ZERO));
    }

    /// Трата будущей датой уменьшает «свободно» сразу, доход будущей датой — только когда придёт.
    #[test]
    fn future_dated_records() {
        let mut card = acc("CARD", "THB", false, "1000");
        card.balance_end = dec("1500"); // +700 доход, −200 расход
        let f = free_money(&[card], &[], dec("700"), &[], "THB", d(1, 18), d(1, 31));
        assert_eq!((f.ahead, f.free), (dec("200"), dec("800")));
    }

    #[test]
    fn rounding() {
        let per = |free: &str| {
            let mut f = calc(&[acc("CARD", "THB", false, free)], &[], &[]);
            f.days_left = 1;
            f.per_day()
        };
        assert_eq!(
            (per("835"), per("57.9"), per("0.4"), per("123456")),
            (dec("830"), dec("57"), dec("0"), dec("120000"))
        );
        assert_eq!((whole_down(dec("99.90")), whole_down(dec("-3.20"))), (dec("99"), dec("-4")));
        assert_eq!((whole(dec("10.50")), whole(dec("10.49"))), (dec("11"), dec("10")));
        assert_eq!(
            (same_day_last_month(d(3, 31)), same_day_last_month(d(1, 18))),
            (d(2, 28), NaiveDate::from_ymd_opt(2026, 12, 18).unwrap())
        );
    }

    #[test]
    fn steps_until_balance_and_first_expense() {
        let s = |balance, expense, plan| Start { balance, expense, plan }.fresh();
        assert!(s(false, true, true) && s(true, false, true));
        assert!(!s(true, true, false), "без регулярных платежей число уже верное");
    }
}
