//! Домен «Кредиты»: карточка поверх обычных планов и расписание её платежей.
//!
//! Платежи кредита — вхождения плана (раз в месяц). Своя сумма месяца лежит отдельно от плана (`Amounts`),
//! `0` значит «в этот месяц платежа нет». Расписание кредита — у последнего плана серии: прежние планы хранят только
//! оплаченное и пропущенное (платёж там снова ждёт оплаты, только если его операцию удалили или пропуск сняли).

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Months, NaiveDate};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::domain::Plan;

/// Больше платежей в срок кредита не ввести (50 лет).
pub const MAX_PAYMENTS: usize = 600;

/// Вид кредита: подсказывает, что вводить и что показывать.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoanKind {
    /// Равные платежи: машина, телефон, рассрочка.
    #[default]
    Equal,
    /// Суммы по месяцам: покупки одним счётом.
    ByMonth,
    /// Кредитная карта: минимальный платёж и долг, срока нет.
    Card,
    /// Ипотека: платёж, срок и отдельно долг банку.
    Mortgage,
}

impl LoanKind {
    pub const ALL: [LoanKind; 4] = [LoanKind::Equal, LoanKind::ByMonth, LoanKind::Card, LoanKind::Mortgage];

    pub fn as_str(&self) -> &'static str {
        match self {
            LoanKind::Equal => "EQUAL",
            LoanKind::ByMonth => "BY_MONTH",
            LoanKind::Card => "CARD",
            LoanKind::Mortgage => "MORTGAGE",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// Долг из выписки ведётся у карты и ипотеки.
    pub fn has_debt(&self) -> bool {
        matches!(self, LoanKind::Card | LoanKind::Mortgage)
    }
}

/// Карточка кредита; `id` — серия его планов.
#[derive(Debug, Clone, PartialEq)]
pub struct Loan {
    pub id: Uuid,
    pub project_id: Uuid,
    pub kind: LoanKind,
    pub debt: Option<Decimal>,
    pub debt_on: Option<NaiveDate>,
    pub closed_on: Option<NaiveDate>,
}

/// Свои суммы дат плана; нет даты — обычная сумма плана.
pub type Amounts = BTreeMap<NaiveDate, Decimal>;

/// Что изменить вместе — одной SQL-транзакцией.
#[derive(Debug, Default)]
pub struct Change {
    pub update: Vec<Plan>,
    pub insert: Vec<Plan>,
    pub loan: Option<Loan>,
    /// Все свои суммы плана целиком: прежние заменяются.
    pub amounts: Vec<(Uuid, Amounts)>,
    pub skips: Vec<SkipChange>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SkipChange {
    Add {
        plan: Uuid,
        date: NaiveDate,
        by: Uuid,
        moved_to: Option<NaiveDate>,
    },
    Remove {
        plan: Uuid,
        date: NaiveDate,
    },
    /// Куда теперь перенесён уже пропущенный платёж.
    Move {
        plan: Uuid,
        date: NaiveDate,
        to: Option<NaiveDate>,
    },
}

/// Каким должно стать расписание нерешённых платежей.
#[derive(Debug, Clone, PartialEq)]
pub enum Term {
    /// Ближайший платёж и сколько их осталось.
    Count(NaiveDate, usize),
    /// Срока нет или он пока не известен.
    Endless(NaiveDate),
    /// Дата и сумма каждого платежа.
    Rows(Vec<(NaiveDate, Decimal)>),
}

/// Почему расписание не построить; текст — в словаре фичи.
#[derive(Debug, Clone, PartialEq)]
pub enum ScheduleError {
    /// Даты по месяцам — не одного числа или повторяются.
    DifferentDays,
    /// Ближайший платёж не позже уже решённого.
    BeforeSolved(NaiveDate),
    NoPayments,
    /// Больше [`MAX_PAYMENTS`] платежей.
    TooLong,
}

/// Новое расписание: план (`next`) и его суммы; `old` — закрытый прежний план, если правило дат сменилось.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub next: Plan,
    pub amounts: Amounts,
    pub old: Option<(Plan, Amounts)>,
}

impl Plan {
    /// Даты правила с `from` без учёта окончания.
    pub fn rule_from(&self, from: NaiveDate) -> impl Iterator<Item = NaiveDate> + '_ {
        let from = self.effective_from.map_or(from, |e| e.max(from));
        (0..).map_while(|k| self.nth(k)).skip_while(move |d| *d < from)
    }

    fn on_rule(&self, date: NaiveDate) -> bool {
        self.rule_from(date).next() == Some(date)
    }

    pub fn amount_on(&self, amounts: &Amounts, date: NaiveDate) -> Decimal {
        amounts.get(&date).copied().unwrap_or(self.amount)
    }

    /// Нерешённые даты по порядку; у плана без срока — до последней даты со своей суммой.
    fn open_dates(&self, amounts: &Amounts, solved: &BTreeSet<NaiveDate>) -> Vec<NaiveDate> {
        let Some(last) = self.end_on.or_else(|| amounts.keys().last().copied()) else { return Vec::new() };
        self.rule_from(NaiveDate::MIN)
            .take_while(|d| *d <= last)
            .filter(|d| !solved.contains(d) && !self.amount_on(amounts, *d).is_zero())
            .collect()
    }
}

/// Перестроить нерешённые платежи `plan`: суммы и срок меняются на месте; если новых дат нет в его правиле, а
/// решённые платежи уже есть, прежний план закрывается на последнем из них и серию продолжает новый.
/// Поправленные месяцы сохраняются, пока не меняется сам платёж `amount`: при смене даты — по порядку платежей.
pub fn reschedule(
    plan: &Plan,
    amounts: &Amounts,
    solved: &BTreeSet<NaiveDate>,
    amount: Decimal,
    term: Term,
) -> Result<Schedule, ScheduleError> {
    let (first, rows) = match &term {
        Term::Count(_, 0) => return Err(ScheduleError::NoPayments),
        Term::Count(_, n) if *n > MAX_PAYMENTS => return Err(ScheduleError::TooLong),
        Term::Count(d, _) | Term::Endless(d) => (*d, None),
        Term::Rows(rows) => {
            let map: Amounts = rows.iter().copied().collect();
            if map.len() != rows.len() {
                return Err(ScheduleError::DifferentDays);
            }
            let first = *map.keys().next().ok_or(ScheduleError::NoPayments)?;
            if map.keys().last().is_some_and(|d| *d >= months_later(first, MAX_PAYMENTS as u32)) {
                return Err(ScheduleError::TooLong);
            }
            (first, Some(map))
        }
    };
    let keep = rows.is_none() && amount == plan.amount;
    let stays = match &rows {
        Some(r) => r.keys().all(|d| plan.on_rule(*d) && !solved.contains(d)),
        None => plan.on_rule(first),
    };
    // Суммы по месяцам лежат у дат; обычная сумма плана на месте не меняется — она нужна пропущенным месяцам.
    let amount = match &rows {
        Some(_) if stays => plan.amount,
        Some(r) => r[&first],
        None => amount,
    };
    let last_solved = solved.last().copied();
    if stays {
        let (end, wanted) = wanted_on(plan, solved, first, &term, rows.as_ref());
        let mut next = plan.clone();
        next.amount = amount;
        next.end_on = end.map(|e| last_solved.map_or(e, |s| s.max(e)));
        let mut out: Amounts = amounts
            .iter()
            .filter(|(d, a)| {
                solved.contains(d) || (keep && **d >= first && !a.is_zero() && end.is_none_or(|e| **d <= e))
            })
            .map(|(d, a)| (*d, *a))
            .collect();
        apply(&next, &mut out, solved, first, wanted.as_ref());
        return Ok(Schedule { next, amounts: out, old: None });
    }

    // Новое правило дат — с первого платежа.
    let mut next = plan.clone();
    next.start_on = first;
    next.effective_from = None;
    next.amount = amount;
    let old = match last_solved {
        Some(last) if first <= last => return Err(ScheduleError::BeforeSolved(last)),
        Some(last) => {
            let mut old = plan.clone();
            old.end_on = Some(last);
            // Нерешённые платежи до последнего решённого теперь в новом расписании: здесь их больше нет.
            let mut kept: Amounts = amounts.iter().filter(|(d, _)| solved.contains(d)).map(|(d, a)| (*d, *a)).collect();
            for d in plan.rule_from(NaiveDate::MIN).take_while(|d| *d < last).filter(|d| !solved.contains(d)) {
                kept.insert(d, Decimal::ZERO);
            }
            next.id = Uuid::new_v4();
            next.effective_from = last.succ_opt();
            Some((old, kept))
        }
        None => {
            if let Some(from) = plan.effective_from.filter(|f| first < *f) {
                return Err(ScheduleError::BeforeSolved(from.pred_opt().unwrap_or(from)));
            }
            next.effective_from = plan.effective_from;
            None
        }
    };
    if rows.as_ref().is_some_and(|r| r.keys().any(|d| !next.on_rule(*d))) {
        return Err(ScheduleError::DifferentDays);
    }
    let none = BTreeSet::new();
    let (end, wanted) = wanted_on(&next, &none, first, &term, rows.as_ref());
    next.end_on = end;
    let mut out = Amounts::new();
    if keep {
        let custom = plan.open_dates(amounts, solved).into_iter().map(|d| plan.amount_on(amounts, d));
        for (d, a) in next.rule_from(first).zip(custom).filter(|(d, _)| end.is_none_or(|e| *d <= e)) {
            if a != amount {
                out.insert(d, a);
            }
        }
    }
    apply(&next, &mut out, &none, first, wanted.as_ref());
    Ok(Schedule { next, amounts: out, old })
}

/// Последняя дата и суммы по датам для нового срока.
fn wanted_on(
    plan: &Plan,
    solved: &BTreeSet<NaiveDate>,
    first: NaiveDate,
    term: &Term,
    rows: Option<&Amounts>,
) -> (Option<NaiveDate>, Option<Amounts>) {
    match term {
        Term::Count(_, n) => (plan.rule_from(first).filter(|d| !solved.contains(d)).take(*n).last(), None),
        Term::Endless(_) => (None, None),
        Term::Rows(_) => (rows.and_then(|r| r.keys().last().copied()), rows.cloned()),
    }
}

/// Убрать нерешённые даты раньше `first` и записать суммы по датам: пропущенный в списке месяц — без платежа.
fn apply(plan: &Plan, out: &mut Amounts, solved: &BTreeSet<NaiveDate>, first: NaiveDate, wanted: Option<&Amounts>) {
    let stop = wanted.and_then(|w| w.keys().last().copied()).unwrap_or(first).max(first);
    for d in plan.rule_from(NaiveDate::MIN).take_while(|d| *d <= stop).filter(|d| !solved.contains(d)) {
        let a = match wanted {
            Some(w) => w.get(&d).copied().unwrap_or_default(),
            None if d < first => Decimal::ZERO,
            None => continue,
        };
        if a == plan.amount {
            out.remove(&d);
        } else {
            out.insert(d, a);
        }
    }
}

/// Пропуск платежа кредита со сроком: он переезжает в конец с той же суммой `a`. `None` — у плана нет срока.
pub fn move_to_end(plan: &Plan, amounts: &Amounts, a: Decimal) -> Option<(Plan, Amounts, NaiveDate)> {
    let to = plan.rule_from(plan.end_on?.succ_opt()?).next()?;
    let (mut next, mut out) = (plan.clone(), amounts.clone());
    next.end_on = Some(to);
    if a == plan.amount {
        out.remove(&to);
    } else {
        out.insert(to, a);
    }
    Some((next, out, to))
}

/// Пропуск сняли: перенесённый платёж `moved` убирается, следующие за ним сдвигаются на его место.
/// `Err` — среди них есть решённый, убрать платёж уже нельзя.
pub fn move_back(
    plan: &Plan,
    amounts: &Amounts,
    solved: &BTreeSet<NaiveDate>,
    moved: NaiveDate,
) -> Result<(Plan, Amounts, Vec<NaiveDate>), ()> {
    let end = plan.end_on.unwrap_or(moved);
    let tail: Vec<NaiveDate> = plan.rule_from(moved).take_while(|d| *d <= end).collect();
    if tail.is_empty() || tail.iter().any(|d| solved.contains(d)) {
        return Err(());
    }
    let (mut next, mut out) = (plan.clone(), amounts.clone());
    for d in &tail {
        out.remove(d);
    }
    for pair in tail.windows(2) {
        if let Some(a) = amounts.get(&pair[1]) {
            out.insert(pair[0], *a);
        }
    }
    next.end_on = plan.rule_from(NaiveDate::MIN).take_while(|d| *d < end).last().or(plan.end_on);
    Ok((next, out, tail))
}

/// Дата через `n` месяцев (подсказка следующей строки в форме).
pub fn months_later(date: NaiveDate, n: u32) -> NaiveDate {
    date.checked_add_months(Months::new(n)).unwrap_or(date)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Name, PlanData, Recurrence};
    use kernel::i18n::Lang;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn n(v: i64) -> Decimal {
        Decimal::from(v)
    }

    /// 1000 в месяц с 15.01.2027, шесть платежей.
    fn plan() -> Plan {
        Plan::create(
            Uuid::nil(),
            Uuid::nil(),
            PlanData {
                name: Name { text: "Телефон".into(), lang: Lang::Ru, ru: None, en: None, th: None },
                tx_kind: "EXPENSE".into(),
                account_code: "CARD".into(),
                category_code: Some("PHONE".into()),
                to_account_code: None,
                amount: n(1000),
                recurrence: Recurrence::Monthly,
                interval: 1,
                start_on: d(2027, 1, 15),
                end_on: Some(d(2027, 6, 15)),
                active: true,
                for_person_code: None,
            },
        )
        .unwrap()
    }

    fn open(s: &Schedule, solved: &BTreeSet<NaiveDate>) -> Vec<(NaiveDate, Decimal)> {
        s.next.open_dates(&s.amounts, solved).into_iter().map(|x| (x, s.next.amount_on(&s.amounts, x))).collect()
    }

    #[test]
    fn term_changes_in_place() {
        let (p, solved) = (plan(), BTreeSet::from([d(2027, 1, 15), d(2027, 2, 15)]));
        let custom = Amounts::from([(d(2027, 4, 15), n(700))]);
        let s = reschedule(&p, &custom, &solved, n(1000), Term::Count(d(2027, 3, 15), 3)).unwrap();
        assert!(s.old.is_none() && s.next.id == p.id);
        assert_eq!(
            open(&s, &solved),
            vec![(d(2027, 3, 15), n(1000)), (d(2027, 4, 15), n(700)), (d(2027, 5, 15), n(1000))]
        );
        let s = reschedule(&p, &custom, &solved, n(1200), Term::Count(d(2027, 3, 15), 2)).unwrap();
        assert_eq!(
            open(&s, &solved),
            vec![(d(2027, 3, 15), n(1200)), (d(2027, 4, 15), n(1200))],
            "новый платёж — для всех"
        );
        let s = reschedule(&p, &custom, &solved, n(1000), Term::Endless(d(2027, 3, 15))).unwrap();
        assert_eq!((s.next.end_on, s.amounts.len()), (None, 1), "срок неизвестен, поправленный месяц остался");
        assert_eq!(
            reschedule(&p, &custom, &solved, n(1), Term::Count(d(2027, 3, 15), 0)),
            Err(ScheduleError::NoPayments)
        );
    }

    /// Ближайший платёж перенесли на месяц: пропавший месяц — без платежа, число платежей — как попросили.
    #[test]
    fn later_first_payment_on_the_same_day() {
        let (p, solved) = (plan(), BTreeSet::from([d(2027, 1, 15)]));
        let s = reschedule(&p, &Amounts::new(), &solved, n(1000), Term::Count(d(2027, 3, 15), 2)).unwrap();
        assert!(s.old.is_none());
        assert_eq!(open(&s, &solved), vec![(d(2027, 3, 15), n(1000)), (d(2027, 4, 15), n(1000))]);
        assert_eq!(s.amounts.get(&d(2027, 2, 15)), Some(&Decimal::ZERO));
    }

    /// Сменили число: оплаченное и дыра до него остаются у прежнего плана, поправленные месяцы переезжают по порядку.
    #[test]
    fn new_day_continues_the_series() {
        let (p, solved) = (plan(), BTreeSet::from([d(2027, 2, 15)]));
        let custom = Amounts::from([(d(2027, 4, 15), n(700))]);
        let s = reschedule(&p, &custom, &solved, n(1000), Term::Count(d(2027, 3, 5), 5)).unwrap();
        let (old, kept) = s.old.clone().unwrap();
        assert_eq!((old.id, old.end_on, s.next.series_id), (p.id, Some(d(2027, 2, 15)), p.id));
        assert_eq!(
            kept,
            Amounts::from([(d(2027, 1, 15), Decimal::ZERO)]),
            "январь не оплачен, но он уже в новом расписании"
        );
        let left = open(&s, &BTreeSet::new());
        assert_eq!(left.len(), 5);
        assert_eq!((left[0], left[2]), ((d(2027, 3, 5), n(1000)), (d(2027, 5, 5), n(700))), "третий по счёту платёж");
        assert_eq!(
            reschedule(&p, &custom, &solved, n(1000), Term::Count(d(2027, 2, 5), 5)),
            Err(ScheduleError::BeforeSolved(d(2027, 2, 15)))
        );
        // Ничего не решено — новый план не нужен.
        let s = reschedule(&p, &custom, &BTreeSet::new(), n(1000), Term::Count(d(2027, 1, 31), 2)).unwrap();
        assert_eq!((s.next.id, s.old.is_none()), (p.id, true));
        assert_eq!(open(&s, &BTreeSet::new()), vec![(d(2027, 1, 31), n(1000)), (d(2027, 2, 28), n(1000))]);
    }

    #[test]
    fn rows_by_month() {
        let rows = |v: &[(NaiveDate, i64)]| Term::Rows(v.iter().map(|(d, a)| (*d, n(*a))).collect());
        let none = BTreeSet::new();
        let s = reschedule(
            &plan(),
            &Amounts::new(),
            &none,
            n(1),
            rows(&[(d(2027, 1, 25), 300), (d(2027, 2, 25), 200), (d(2027, 4, 25), 100)]),
        )
        .unwrap();
        assert_eq!(
            open(&s, &none),
            vec![(d(2027, 1, 25), n(300)), (d(2027, 2, 25), n(200)), (d(2027, 4, 25), n(100))],
            "март — без платежа"
        );
        assert_eq!(s.next.end_on, Some(d(2027, 4, 25)));
        for bad in [
            rows(&[(d(2027, 1, 25), 300), (d(2027, 2, 20), 200)]),
            rows(&[(d(2027, 1, 25), 300), (d(2027, 1, 25), 200)]),
        ] {
            assert_eq!(reschedule(&plan(), &Amounts::new(), &none, n(1), bad), Err(ScheduleError::DifferentDays));
        }
        assert_eq!(reschedule(&plan(), &Amounts::new(), &none, n(1), rows(&[])), Err(ScheduleError::NoPayments));
        // Убрали месяц из середины и дописали в конец — на месте.
        let paid = BTreeSet::from([d(2027, 1, 25)]);
        let s2 =
            reschedule(&s.next, &s.amounts, &paid, n(1), rows(&[(d(2027, 4, 25), 150), (d(2027, 5, 25), 50)])).unwrap();
        assert!(s2.old.is_none());
        assert_eq!(open(&s2, &paid), vec![(d(2027, 4, 25), n(150)), (d(2027, 5, 25), n(50))]);
    }

    /// Пропустили два платежа с разными суммами: оба в конце; сняли первый пропуск — второй остался и сдвинулся.
    #[test]
    fn skipped_payments_move_to_the_end_and_back() {
        let p = plan();
        let custom = Amounts::from([(d(2027, 1, 15), n(100)), (d(2027, 2, 15), n(200))]);
        let (p1, a1, to1) = move_to_end(&p, &custom, n(100)).unwrap();
        let (p2, a2, to2) = move_to_end(&p1, &a1, n(200)).unwrap();
        assert_eq!((to1, to2, p2.end_on), (d(2027, 7, 15), d(2027, 8, 15), Some(d(2027, 8, 15))));
        assert_eq!((a2[&to1], a2[&to2]), (n(100), n(200)));
        let solved = BTreeSet::from([d(2027, 2, 15)]);
        let (p3, a3, tail) = move_back(&p2, &a2, &solved, to1).unwrap();
        assert_eq!((p3.end_on, a3.get(&to1), a3.get(&to2)), (Some(to1), Some(&n(200)), None));
        assert_eq!(tail, vec![to1, to2]);
        assert_eq!(move_back(&p2, &a2, &BTreeSet::from([to2]), to1), Err(()), "перенесённое уже оплачено");
        let mut endless = p;
        endless.end_on = None;
        assert!(move_to_end(&endless, &custom, n(1)).is_none());
    }
}
