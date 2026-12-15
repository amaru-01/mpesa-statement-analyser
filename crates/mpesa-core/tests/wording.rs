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
TST1000008 2024-06-03 08:00:00 Customer Transfer Fuliza MPesato - 2547***003 Zed Madeup Completed 0.00 -50.00 910.00
TST1000009 2024-06-03 09:00:00 Customer Send Money to 2547***004 TEST PERSON Completed 0.00 -60.00 850.00
TST1000010 2024-06-03 10:00:00 Transfer from 2547***005 TEST PERSON Completed 70.00 0.00 920.00
TST1000011 2024-06-03 11:00:00 Customer Payment to 2547***006 TEST PERSON Completed 80.00 0.00 1,000.00
TST1000012 2024-06-03 12:00:00 Small Business Withdrawal from Business Account to 2547***007 TEST PERSON Completed 90.00 0.00 1,090.00
TST1000013 2024-06-03 13:00:00 Small Business Payment to Customer via 2547***008 TEST PERSON Completed 15.00 0.00 1,105.00
TST1000017 2024-06-04 08:00:00 Small Business Payment toCustomer via Zed Madeup from Zed Madeup Completed 12.00 0.00 1,142.00
TST1000014 2024-06-03 14:00:00 Loan Payments to 2547***009 TEST PERSON Completed 25.00 0.00 1,130.00
TST1000015 2024-06-03 15:00:00 Offnet C2B Transfer to 2547***010 TEST PERSON Completed 0.00 -35.00 1,095.00
TST1000016 2024-06-03 16:00:00 Receive International Transfer From 123456 - TEST SENDER Original conversation ID is AB1234 Completed 500.00 0.00 1,595.00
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
    assert_eq!(category_of(&r, "TST1000008"), "Sent to people");
    assert_eq!(category_of(&r, "TST1000009"), "Sent to people");
    assert_eq!(category_of(&r, "TST1000010"), "Received from people");
    assert_eq!(category_of(&r, "TST1000011"), "Received from people");
    assert_eq!(
        category_of(&r, "TST1000012"),
        "Pochi & business payments received"
    );
    assert_eq!(
        category_of(&r, "TST1000013"),
        "Pochi & business payments received"
    );
    assert_eq!(
        category_of(&r, "TST1000017"),
        "Pochi & business payments received"
    );
    assert_eq!(category_of(&r, "TST1000014"), "Savings & loans");
    assert_eq!(category_of(&r, "TST1000015"), "Sent to people");
    assert_eq!(category_of(&r, "TST1000016"), "International transfers");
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
            ("out", "Totally Unknown Wording NAME"),
        ]
    );
}
