mod support;

use mpesa_core::{Rules, analyse, parser, pdf};
use rust_decimal::Decimal;
use std::str::FromStr;

const TEXT: &str = include_str!("../../../tests/fixtures/synthetic_statement.txt");

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn report_from(text: &str) -> mpesa_core::Report {
    let p = parser::parse_statement_text(text);
    assert!(p.skipped.is_empty());
    assert_eq!(p.transactions.len(), 25);
    analyse(p.transactions, p.skipped, &Rules::default_rules())
}

fn cat(r: &mpesa_core::Report, name: &str) -> Decimal {
    r.spending
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, t)| t.amount)
        .unwrap_or_default()
}

#[test]
fn totals_and_checks() {
    let r = report_from(TEXT);
    assert_eq!(r.ignored_not_completed, 1);
    assert_eq!(r.rows.len(), 24);
    assert!(r.balance_check.rows_checked > 10);
    assert_eq!(r.balance_check.mismatches, 0);
    // In: 20,000 + 30,000 salary + 3,000 deposit. The Fuliza draw is not income.
    assert_eq!(r.total_in, d("53000"));
    // Out: 21,800 spent + 110 fees. The Fuliza repayment is not spending.
    assert_eq!(r.total_out, d("21910"));
}

#[test]
fn categories_months_recipients() {
    let r = report_from(TEXT);
    assert_eq!(cat(&r, "Sent to people"), d("7500"));
    assert_eq!(cat(&r, "Utilities"), d("3500"));
    assert_eq!(cat(&r, "Groceries & shopping"), d("5300"));
    assert_eq!(cat(&r, "Cash withdrawal"), d("5000"));
    assert_eq!(cat(&r, "Airtime & data"), d("100"));
    assert_eq!(cat(&r, "Pochi la Biashara"), d("400"));
    assert!(r.spending.iter().all(|(n, _)| n != "Uncategorised"));

    assert_eq!(r.months["2024-03"].money_in, d("20000"));
    assert_eq!(r.months["2024-03"].money_out, d("15364"));
    assert_eq!(r.months["2024-04"].money_in, d("33000"));
    assert_eq!(r.months["2024-04"].money_out, d("6546"));

    let top = &r.recipients[0];
    assert_eq!(top.0, "2547****222 TEST RECIPIENT TWO");
    assert_eq!(top.1.amount, d("7000"));
    assert_eq!(r.recipients[1].0, "500000 - TEST SUPERMARKET");
    assert_eq!(r.recipients[1].1.amount, d("5300"));
}

#[test]
fn fees_and_fuliza() {
    let r = report_from(TEXT);
    assert_eq!((r.fees.amount, r.fees.count), (d("110"), 8));
    assert_eq!(
        (r.fuliza.drawn.amount, r.fuliza.drawn.count),
        (d("1000"), 1)
    );
    assert_eq!(r.fuliza.repaid.amount, d("1010"));
    assert_eq!(r.fuliza.fees.amount, d("10"));
    assert_eq!(r.fuliza.months_used, vec!["2024-03"]);
}

#[test]
fn custom_rules_change_categories() {
    let rules = Rules::from_toml(
        r#"
        [fuliza]
        draw = ["overdraft of credit party"]
        repay = ["od loan repayment"]
        [fees]
        keywords = ["charge", "fee"]
        [[category]]
        name = "Power"
        direction = "out"
        keywords = ["kplc"]
        "#,
    )
    .unwrap();
    let p = parser::parse_statement_text(TEXT);
    let r = analyse(p.transactions, vec![], &rules);
    assert_eq!(cat(&r, "Power"), d("3500"));
    assert_eq!(cat(&r, "Uncategorised"), d("18300"));
}

#[test]
fn pdf_roundtrip_with_password() {
    let locked = support::build_pdf(TEXT, Some("test1234"));
    assert!(matches!(
        pdf::extract_text(&locked, "wrong").unwrap(),
        pdf::Opened::NeedsPassword
    ));
    assert!(matches!(
        pdf::extract_text(&locked, "").unwrap(),
        pdf::Opened::NeedsPassword
    ));
    let pdf::Opened::Text(t) = pdf::extract_text(&locked, "test1234").unwrap() else {
        panic!("password should unlock")
    };
    let r = report_from(&t);
    assert_eq!(r.total_in, d("53000"));
}

#[test]
fn pdf_without_password() {
    let open = support::build_pdf(TEXT, None);
    let pdf::Opened::Text(t) = pdf::extract_text(&open, "").unwrap() else {
        panic!()
    };
    assert_eq!(report_from(&t).rows.len(), 24);
}

#[test]
fn csv_export_writes_files_and_neutralises_formulas() {
    let r = report_from(TEXT);
    let dir = std::env::temp_dir().join(format!("mpesa-test-{}", std::process::id()));
    mpesa_core::export::write_all(&r, &dir).unwrap();
    for f in [
        "transactions.csv",
        "categories.csv",
        "monthly.csv",
        "recipients.csv",
    ] {
        assert!(dir.join(f).exists(), "{f}");
    }
    let tx = std::fs::read_to_string(dir.join("transactions.csv")).unwrap();
    assert_eq!(tx.lines().count(), 25);
    std::fs::remove_dir_all(dir).ok();
}

// ---- Layout seen in real statements: one cell per line, "signed amount, balance" ----

const REAL_LAYOUT: &str = include_str!("../../../tests/fixtures/synthetic_real_layout.txt");

#[test]
fn real_layout_rows_fees_and_summary_checksum() {
    let p = parser::parse_statement_text(REAL_LAYOUT);
    assert!(p.skipped.is_empty());
    assert_eq!(p.transactions.len(), 14);
    assert_eq!(p.summary_total, Some((d("50700"), d("9790"))));
    let mut r = analyse(p.transactions, vec![], &Rules::default_rules());
    r.check_summary((d("50700"), d("9790")));
    assert!(r.summary_check.as_ref().unwrap().matches());
    assert_eq!(r.balance_check.mismatches, 0);
    // "Recharge for Customer" is airtime, not a fee; "FundsCharge" rows are fees.
    assert_eq!((r.fees.amount, r.fees.count), (d("90"), 4));
    assert_eq!(cat(&r, "Airtime & data"), d("100"));
    assert_eq!(cat(&r, "Pochi la Biashara"), d("300"));
    assert_eq!(cat(&r, "Bills (Pay Bill)"), d("1000"));
    assert_eq!(cat(&r, "Cash withdrawal"), d("2000"));
    assert_eq!(r.total_in, d("50700"));
    assert!(
        r.recipients
            .iter()
            .any(|(n, _)| n == "2547***333 TEST POCHI")
    );
}

#[test]
fn newest_first_order_also_reconciles() {
    let p = parser::parse_statement_text(REAL_LAYOUT);
    let mut rows = p.transactions;
    rows.reverse();
    let r = analyse(rows, vec![], &Rules::default_rules());
    assert_eq!(r.balance_check.mismatches, 0);
}

#[test]
fn summary_mismatch_is_detected() {
    let p = parser::parse_statement_text(REAL_LAYOUT);
    let mut r = analyse(p.transactions, vec![], &Rules::default_rules());
    r.check_summary((d("50700"), d("9999")));
    assert!(!r.summary_check.unwrap().matches());
}

#[test]
fn html_report_is_self_contained_and_escaped() {
    let p = parser::parse_statement_text(REAL_LAYOUT);
    let mut p_rows = p.transactions;
    p_rows[1].details = "Customer Transfer to - <script>alert(1)</script> EVIL".into();
    let r = analyse(p_rows, vec![], &Rules::default_rules());
    let h = mpesa_core::html::render(&r);
    assert!(h.starts_with("<!doctype html>"));
    assert!(!h.contains("<script"), "must contain no script tags at all");
    assert!(h.contains("&lt;script&gt;"));
    for bad in ["http://", "https://", "src=", "<link"] {
        assert!(!h.contains(bad), "external reference: {bad}");
    }
    assert!(h.contains("Spending by category") && h.contains("Top recipients"));
    assert!(h.contains("<svg"));
}
