//! Turns the text of a statement into [`Transaction`]s.
//!
//! The parser ignores line layout on purpose: PDF text extraction often splits
//! cells or wraps `Details` unpredictably. Instead the text is flattened and cut
//! at every `RECEIPT YYYY-MM-DD HH:MM:SS` anchor; each chunk must then end with
//! `STATUS paid_in withdrawn balance` or `STATUS signed_amount balance`.

use chrono::NaiveDateTime;
use regex::Regex;
use rust_decimal::Decimal;
use std::str::FromStr;
use std::sync::OnceLock;

use crate::model::Transaction;

#[derive(Debug, Default)]
pub struct ParseOutcome {
    pub transactions: Vec<Transaction>,
    /// Anchors found whose row could not be read (receipt numbers only; no details).
    pub skipped: Vec<String>,
    /// `TOTAL:` line of the SUMMARY table (paid in, paid out), if present.
    pub summary_total: Option<(Decimal, Decimal)>,
}

/// The SUMMARY table ends with `TOTAL: <paid in> <paid out>`; used as a checksum.
fn summary_total(flat: &str) -> Option<(Decimal, Decimal)> {
    static R: OnceLock<Regex> = OnceLock::new();
    let re = R.get_or_init(|| Regex::new(r"TOTAL:\s+([\d,]+\.\d{2})\s+([\d,]+\.\d{2})").unwrap());
    let c = re.captures(flat)?;
    Some((parse_amount(&c[1])?, parse_amount(&c[2])?))
}

fn anchor_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"\b([A-Z0-9]{10}) (\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2})\b").unwrap()
    })
}

fn body_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r"(?i)^(.*?)\s+(completed|failed|cancell?ed|pending|reversed)\s+(-?[\d,]+\.\d{2})\s+(-?[\d,]+\.\d{2})(?:\s+(-?[\d,]+\.\d{2}))?",
        )
        .unwrap()
    })
}

fn page_noise_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)page \d+ of \d+").unwrap())
}

pub fn parse_amount(s: &str) -> Option<Decimal> {
    Decimal::from_str(&s.replace(',', "")).ok()
}

pub fn parse_statement_text(text: &str) -> ParseOutcome {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let anchors: Vec<_> = anchor_re().captures_iter(&flat).collect();
    let mut out = ParseOutcome {
        summary_total: summary_total(&flat),
        ..Default::default()
    };

    for (i, cap) in anchors.iter().enumerate() {
        let whole = cap.get(0).unwrap();
        let end = anchors
            .get(i + 1)
            .map(|n| n.get(0).unwrap().start())
            .unwrap_or(flat.len());
        let receipt = cap[1].to_string();
        let rest = &flat[whole.end()..end];

        let parsed = (|| {
            let time = NaiveDateTime::parse_from_str(&cap[2], "%Y-%m-%d %H:%M:%S").ok()?;
            let b = body_re().captures(rest.trim())?;
            let details = page_noise_re()
                .replace_all(b[1].trim(), "")
                .trim()
                .to_string();
            // Two layouts exist: "Paid In, Withdrawn, Balance" (three amounts) and
            // "signed amount, Balance" (two amounts; negative = withdrawn).
            let (paid_in, withdrawn, balance) = match b.get(5) {
                Some(bal) => (
                    parse_amount(&b[3])?.abs(),
                    parse_amount(&b[4])?.abs(),
                    parse_amount(bal.as_str())?,
                ),
                None => {
                    let amount = parse_amount(&b[3])?;
                    let balance = parse_amount(&b[4])?;
                    if amount.is_sign_negative() {
                        (Decimal::ZERO, amount.abs(), balance)
                    } else {
                        (amount, Decimal::ZERO, balance)
                    }
                }
            };
            Some(Transaction {
                receipt: receipt.clone(),
                time,
                details,
                status: b[2].to_string(),
                paid_in,
                withdrawn,
                balance,
            })
        })();

        match parsed {
            Some(t) => out.transactions.push(t),
            None => out.skipped.push(receipt),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wrapped_details_and_negative_withdrawn() {
        let t = "TST0000001 2024-03-01 08:00:00 Customer Transfer to -\n2547****000 TEST PERSON ONE\nCompleted 0.00 -1,500.50 8,499.50\n";
        let o = parse_statement_text(t);
        assert_eq!(o.transactions.len(), 1);
        let x = &o.transactions[0];
        assert_eq!(
            x.details,
            "Customer Transfer to - 2547****000 TEST PERSON ONE"
        );
        assert_eq!(x.withdrawn, Decimal::from_str("1500.50").unwrap());
        assert_eq!(x.balance, Decimal::from_str("8499.50").unwrap());
    }

    #[test]
    fn unreadable_row_is_reported_not_dropped_silently() {
        let o = parse_statement_text("TST0000002 2024-03-01 08:00:00 garbage with no amounts");
        assert!(o.transactions.is_empty());
        assert_eq!(o.skipped, vec!["TST0000002"]);
    }
}
