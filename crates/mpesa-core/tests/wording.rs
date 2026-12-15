//! Made-up rows (fake receipts, names and amounts) for common wording.
use mpesa_core::{Rules, analyse, mask, parser};

const ROWS: &str = "\
TST1000001 2024-06-01 08:00:00 Customer Payment to Pochi la Biashara to - 2547****001 TEST POCHI SHOP Completed 0.00 -100.00 900.00
TST1000002 2024-06-01 09:00:00 Hustler Fund Loan Disbursement Completed 500.00 0.00 1,400.00
TST1000003 2024-06-01 10:00:00 Pay Bill to 4079 - Hustler Fund Loan Repayment Acc. 0000 Completed 0.00 -200.00 1,200.00
TST1000004 2024-06-02 08:00:00 Promotion Payment from 700001 - TEST PROMOTER Completed 50.00 0.00 1,250.00
TST1000005 2024-06-02 09:00:00 KCB-Mpesa Loan Repayment Completed 0.00 -300.00 950.00
TST1000006 2024-06-02 10:00:00 Totally Unknown Wording 12345 TEST NAME Completed 0.00 -10.00 940.00
TST1000007 2024-06-02 11:00:00 Mystery Credit from 2547****002 TEST SENDER Completed 20.00 0.00 960.00
";

fn category_of(r: &mpesa_core::Report, receipt: &str) -> String {
    r.rows
        .iter()
        .find(|c| c.tx.receipt == receipt)
        .unwrap()
        .category
        .clone()
}

#[test]
fn common_wording_is_categorised() {
    let p = parser::parse_statement_text(ROWS);
    assert!(p.skipped.is_empty());
    let r = analyse(p.transactions, vec![], &Rules::default_rules());
    assert_eq!(category_of(&r, "TST1000001"), "Pochi la Biashara");
    assert_eq!(category_of(&r, "TST1000002"), "Savings & loans");
    assert_eq!(category_of(&r, "TST1000003"), "Savings & loans");
    assert_eq!(category_of(&r, "TST1000004"), "Income");
    assert_eq!(category_of(&r, "TST1000005"), "Savings & loans");
    assert_eq!(category_of(&r, "TST1000006"), "Uncategorised");
    assert_eq!(category_of(&r, "TST1000007"), "Other income");
}

#[test]
fn unidentified_summary_is_masked() {
    let p = parser::parse_statement_text(ROWS);
    let r = analyse(p.transactions, vec![], &Rules::default_rules());
    let s = mask::summarise(&r.rows);
    let words: Vec<_> = s
        .unidentified
        .iter()
        .map(|u| (u.direction, u.wording.as_str()))
        .collect();
    assert_eq!(
        words,
        vec![
            ("in", "Mystery Credit from NAME"),
            ("out", "Totally Unknown Wording ##### NAME"),
        ]
    );
}
