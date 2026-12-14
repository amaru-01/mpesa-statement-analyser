use chrono::Datelike;
use rust_decimal::Decimal;
use rust_decimal::prelude::Zero;
use std::collections::BTreeMap;

use crate::model::{Classified, Kind, Transaction};
use crate::rules::Rules;

#[derive(Debug, Clone, Default)]
pub struct Total {
    pub amount: Decimal,
    pub count: usize,
}
impl Total {
    fn add(&mut self, a: Decimal) {
        self.amount += a;
        self.count += 1;
    }
}

#[derive(Debug, Clone, Default)]
pub struct Month {
    pub money_in: Decimal,
    pub money_out: Decimal,
    pub fees: Decimal,
    pub fuliza_drawn: Decimal,
}

#[derive(Debug, Clone, Default)]
pub struct FulizaSummary {
    pub drawn: Total,
    pub repaid: Total,
    pub fees: Total,
    /// Months (YYYY-MM) in which Fuliza was drawn.
    pub months_used: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub rows: Vec<Classified>,
    pub period: Option<(chrono::NaiveDateTime, chrono::NaiveDateTime)>,
    pub ignored_not_completed: usize,
    pub skipped_rows: Vec<String>,
    /// Spending by category, largest first.
    pub spending: Vec<(String, Total)>,
    pub income: Vec<(String, Total)>,
    pub months: BTreeMap<String, Month>,
    /// Outflow recipients, largest first.
    pub recipients: Vec<(String, Total)>,
    pub fees: Total,
    pub fuliza: FulizaSummary,
    pub total_in: Decimal,
    pub total_out: Decimal,
    pub balance_check: BalanceCheck,
    pub summary_check: Option<SummaryCheck>,
}

impl Report {
    /// Compare against the SUMMARY `TOTAL:` (paid in, paid out) from the statement.
    pub fn check_summary(&mut self, stated: (Decimal, Decimal)) {
        let parsed_in = self.rows.iter().map(|r| r.tx.paid_in).sum();
        let parsed_out = self.rows.iter().map(|r| r.tx.withdrawn).sum();
        self.summary_check = Some(SummaryCheck {
            stated_in: stated.0,
            stated_out: stated.1,
            parsed_in,
            parsed_out,
        });
    }
}

/// The statement's own SUMMARY `TOTAL:` compared with the rows we parsed.
#[derive(Debug, Clone)]
pub struct SummaryCheck {
    pub stated_in: Decimal,
    pub stated_out: Decimal,
    pub parsed_in: Decimal,
    pub parsed_out: Decimal,
}

impl SummaryCheck {
    pub fn matches(&self) -> bool {
        self.stated_in == self.parsed_in && self.stated_out == self.parsed_out
    }
}

#[derive(Debug, Clone, Default)]
pub struct BalanceCheck {
    pub rows_checked: usize,
    pub mismatches: usize,
}

fn sorted(m: BTreeMap<String, Total>) -> Vec<(String, Total)> {
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.amount.cmp(&a.1.amount).then(a.0.cmp(&b.0)));
    v
}

/// Check that balances follow from the amounts. Rows sharing a completion time
/// (e.g. a payment and its fee) can be listed in either order, so the check works
/// per timestamp: the running balance plus the group's net change must equal one
/// of the group's printed balances. Works for oldest-first and newest-first.
fn balance_check(all: &[Transaction]) -> BalanceCheck {
    if all.len() < 2 {
        return BalanceCheck::default();
    }
    let mut rows: Vec<&Transaction> = all.iter().collect();
    if rows[0].time > rows[rows.len() - 1].time {
        rows.reverse();
    }
    let (mut running, mut checked, mut mismatches) = (None::<Decimal>, 0, 0);
    for group in rows.chunk_by(|a, b| a.time == b.time) {
        let delta = |t: &Transaction| t.paid_in - t.withdrawn;
        let net: Decimal = group.iter().map(|t| delta(t)).sum();
        let has = |v: Decimal| group.iter().any(|t| t.balance == v);
        let start = running.or_else(|| {
            group
                .iter()
                .map(|t| t.balance - delta(t))
                .find(|c| has(*c + net))
        });
        match start {
            Some(s) if has(s + net) => {
                if running.is_some() {
                    checked += 1;
                }
                running = Some(s + net);
            }
            Some(_) => {
                checked += 1;
                mismatches += 1;
                running = group.last().map(|t| t.balance);
            }
            None => running = group.last().map(|t| t.balance),
        }
    }
    BalanceCheck {
        rows_checked: checked,
        mismatches,
    }
}

pub fn analyse(all: Vec<Transaction>, skipped: Vec<String>, rules: &Rules) -> Report {
    let balance_check = balance_check(&all);
    let ignored_not_completed = all.iter().filter(|t| !t.is_completed()).count();
    let mut rows: Vec<Classified> = all
        .into_iter()
        .filter(Transaction::is_completed)
        .map(|t| rules.classify(t))
        .collect();
    rows.sort_by_key(|r| r.tx.time);

    let mut spending = BTreeMap::<String, Total>::new();
    let mut income = BTreeMap::<String, Total>::new();
    let mut recipients = BTreeMap::<String, Total>::new();
    let mut months = BTreeMap::<String, Month>::new();
    let mut fees = Total::default();
    let mut fuliza = FulizaSummary::default();
    let (mut total_in, mut total_out) = (Decimal::zero(), Decimal::zero());

    for r in &rows {
        let t = &r.tx;
        let key = format!("{:04}-{:02}", t.time.year(), t.time.month());
        let m = months.entry(key.clone()).or_default();
        match r.kind {
            Kind::Spend => {
                spending
                    .entry(r.category.clone())
                    .or_default()
                    .add(t.withdrawn);
                recipients
                    .entry(r.counterparty.clone())
                    .or_default()
                    .add(t.withdrawn);
                m.money_out += t.withdrawn;
                total_out += t.withdrawn;
            }
            Kind::Fee => {
                fees.add(t.withdrawn);
                m.fees += t.withdrawn;
                m.money_out += t.withdrawn;
                total_out += t.withdrawn;
                if rules.is_fuliza_fee(&t.details) {
                    fuliza.fees.add(t.withdrawn);
                }
            }
            Kind::Income => {
                income.entry(r.category.clone()).or_default().add(t.paid_in);
                m.money_in += t.paid_in;
                total_in += t.paid_in;
            }
            Kind::Reversal => {
                m.money_in += t.paid_in;
                total_in += t.paid_in;
                m.money_out += t.withdrawn;
                total_out += t.withdrawn;
            }
            Kind::FulizaDraw => {
                fuliza.drawn.add(t.paid_in);
                m.fuliza_drawn += t.paid_in;
                if !fuliza.months_used.contains(&key) {
                    fuliza.months_used.push(key);
                }
            }
            Kind::FulizaRepay => fuliza.repaid.add(t.withdrawn),
        }
    }

    let period = rows
        .first()
        .zip(rows.last())
        .map(|(a, b)| (a.tx.time, b.tx.time));
    Report {
        rows,
        period,
        ignored_not_completed,
        skipped_rows: skipped,
        spending: sorted(spending),
        income: sorted(income),
        months,
        recipients: sorted(recipients),
        fees,
        fuliza,
        total_in,
        total_out,
        balance_check,
        summary_check: None,
    }
}
