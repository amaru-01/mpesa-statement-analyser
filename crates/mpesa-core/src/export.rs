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

fn to_string(w: csv::Writer<Vec<u8>>) -> Result<String> {
    Ok(String::from_utf8(
        w.into_inner().map_err(|e| e.into_error())?,
    )?)
}

pub fn transactions_csv(report: &Report) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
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
    to_string(w)
}

pub fn categories_csv(report: &Report) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(["direction", "category", "count", "amount"])?;
    for (dir_name, list) in [("out", &report.spending), ("in", &report.income)] {
        for (name, t) in list {
            w.write_record([
                dir_name,
                &safe(name),
                &t.count.to_string(),
                &t.amount.to_string(),
            ])?;
        }
    }
    to_string(w)
}

pub fn monthly_csv(report: &Report) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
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
    to_string(w)
}

pub fn recipients_csv(report: &Report) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(["recipient", "count", "amount"])?;
    for (name, t) in &report.recipients {
        w.write_record([&safe(name), &t.count.to_string(), &t.amount.to_string()])?;
    }
    to_string(w)
}

/// All four CSV files as `(file name, contents)`, built in memory.
pub fn all_csv(report: &Report) -> Result<Vec<(&'static str, String)>> {
    Ok(vec![
        ("transactions.csv", transactions_csv(report)?),
        ("categories.csv", categories_csv(report)?),
        ("monthly.csv", monthly_csv(report)?),
        ("recipients.csv", recipients_csv(report)?),
    ])
}

/// Writes the four CSV files into `dir` (command-line use only).
pub fn write_all(report: &Report, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, body) in all_csv(report)? {
        std::fs::write(dir.join(name), body)?;
    }
    Ok(())
}
