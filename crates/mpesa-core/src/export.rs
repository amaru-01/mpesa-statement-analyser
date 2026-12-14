use anyhow::Result;
use std::path::Path;

use crate::analysis::Report;

/// Stop spreadsheet apps from treating text such as "=HYPERLINK(...)" as a formula.
fn safe(s: &str) -> String {
    match s.chars().next() {
        Some('=' | '+' | '-' | '@') => format!("'{s}"),
        _ => s.to_string(),
    }
}

/// Writes transactions.csv, categories.csv, monthly.csv and recipients.csv into `dir`.
pub fn write_all(report: &Report, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;

    let mut w = csv::Writer::from_path(dir.join("transactions.csv"))?;
    w.write_record([
        "receipt",
        "time",
        "details",
        "kind",
        "category",
        "counterparty",
        "paid_in",
        "withdrawn",
        "balance",
    ])?;
    for r in &report.rows {
        let t = &r.tx;
        w.write_record([
            t.receipt.as_str(),
            &t.time.format("%Y-%m-%d %H:%M:%S").to_string(),
            &safe(&t.details),
            r.kind.label(),
            &safe(&r.category),
            &safe(&r.counterparty),
            &t.paid_in.to_string(),
            &t.withdrawn.to_string(),
            &t.balance.to_string(),
        ])?;
    }
    w.flush()?;

    let mut w = csv::Writer::from_path(dir.join("categories.csv"))?;
    w.write_record(["direction", "category", "count", "amount"])?;
    for (dir_name, list) in [("out", &report.spending), ("in", &report.income)] {
        for (name, t) in list {
            w.write_record([dir_name, name, &t.count.to_string(), &t.amount.to_string()])?;
        }
    }
    w.flush()?;

    let mut w = csv::Writer::from_path(dir.join("monthly.csv"))?;
    w.write_record([
        "month",
        "money_in",
        "money_out",
        "net",
        "fees",
        "fuliza_drawn",
    ])?;
    for (m, v) in &report.months {
        w.write_record([
            m.as_str(),
            &v.money_in.to_string(),
            &v.money_out.to_string(),
            &(v.money_in - v.money_out).to_string(),
            &v.fees.to_string(),
            &v.fuliza_drawn.to_string(),
        ])?;
    }
    w.flush()?;

    let mut w = csv::Writer::from_path(dir.join("recipients.csv"))?;
    w.write_record(["recipient", "count", "amount"])?;
    for (name, t) in &report.recipients {
        w.write_record([&safe(name), &t.count.to_string(), &t.amount.to_string()])?;
    }
    w.flush()?;
    Ok(())
}
