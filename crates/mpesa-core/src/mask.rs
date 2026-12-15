//! Masks statement wording so unidentified rows can be shared or pasted safely.
//!
//! Only the *kind of wording* survives: every digit becomes `#`, everything after the
//! first "to" / "from" / "at" / "by" / "for" (where phone numbers, names, paybill and
//! account details live) becomes `NAME`, and any other ALL-CAPS word (statements print
//! names in capitals) becomes `NAME` unless it is a well-known acronym. Amounts and
//! receipt numbers are never part of the output at all.

use regex::Regex;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::model::{Classified, Kind};

/// Capitalised words that are wording, not people.
const KEEP_CAPS: &[&str] = &[
    "OD", "ATM", "KCB", "NCBA", "SMS", "ID", "PIN", "B2C", "C2B", "B2B", "M-PESA", "M-SHWARI",
    "KPLC",
];

fn marker_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // 1: a marker word. 2: "to"/"from" glued to the end of the previous word (statements
    // print e.g. "MPesato"). 3: "to"/"from" glued to a capitalised next word ("toCustomer").
    R.get_or_init(|| {
        Regex::new(r"(?i)\b(to|from|at|by|for)\b|(to|from)(?:\s|-|\*|\d|$)|(?-i:(to|from)[A-Z])")
            .unwrap()
    })
}

/// Mask one Details string. Output contains no digits and no personal names.
///
/// Wording is kept only up to the first marker (see [`marker_re`]) or the first word
/// containing a digit or `*` (phone numbers, paybill numbers, references); everything
/// after that becomes `NAME`, whatever its capitalisation. Before that point, ALL-CAPS
/// words are masked too.
pub fn mask_details(details: &str) -> String {
    let flat = details.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut end = flat.len();
    if let Some(c) = marker_re().captures(&flat) {
        // End of the marker word itself (not the separator or glued letter after it).
        if let Some(g) = (1..=3).filter_map(|i| c.get(i)).next() {
            end = g.end();
        }
    }
    let mut words: Vec<String> = Vec::new();
    let mut cut = false;
    let mut pos = 0;
    for w in flat.split(' ') {
        let w_end = pos + w.len();
        pos = w_end + 1;
        if w_end > end {
            cut = true;
            break;
        }
        if has_ref(w) {
            cut = true;
            break;
        }
        words.push(mask_word(w));
    }
    if end < flat.len() {
        cut = true;
    }
    if cut {
        words.push("NAME".to_string());
    }
    words.dedup_by(|a, b| a == "NAME" && b == "NAME");
    words.join(" ")
}

/// A word that is a number, phone, reference or account (contains a digit or `*`),
/// except known wording acronyms such as `C2B`.
fn has_ref(w: &str) -> bool {
    (w.chars().any(|c| c.is_ascii_digit()) || w.contains('*')) && !keep_caps(w)
}

fn keep_caps(w: &str) -> bool {
    let t = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-');
    KEEP_CAPS.contains(&t)
}

fn mask_word(w: &str) -> String {
    let is_caps = w.chars().any(|c| c.is_alphabetic())
        && !w.chars().any(|c| c.is_lowercase())
        && w.chars().filter(|c| c.is_alphabetic()).count() >= 2;
    if is_caps && !keep_caps(w) {
        return "NAME".to_string();
    }
    w.to_string()
}

/// One unidentified wording and how often it occurs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unidentified {
    pub direction: &'static str,
    pub wording: String,
    pub count: usize,
}

/// Rows per category and per kind, plus the masked wording of every row that fell
/// into `Uncategorised` / `Other income`. Contains no amounts, codes or names.
#[derive(Debug, Clone, Default)]
pub struct UnidentifiedSummary {
    pub per_category: Vec<(String, usize)>,
    pub per_kind: Vec<(&'static str, usize)>,
    pub unidentified: Vec<Unidentified>,
}

pub fn summarise(rows: &[Classified]) -> UnidentifiedSummary {
    let mut cats = BTreeMap::<String, usize>::new();
    let mut kinds = BTreeMap::<&'static str, usize>::new();
    let mut unknown = BTreeMap::<(&'static str, String), usize>::new();
    for r in rows {
        let outgoing = r.tx.withdrawn > r.tx.paid_in;
        let dir = if outgoing { "out" } else { "in" };
        let key = if outgoing {
            format!("{} (out)", r.category)
        } else {
            format!("{} (in)", r.category)
        };
        *cats.entry(key).or_default() += 1;
        *kinds.entry(r.kind.label()).or_default() += 1;
        let unidentified = matches!(r.kind, Kind::Spend | Kind::Income)
            && (r.category == "Uncategorised" || r.category == "Other income");
        if unidentified {
            *unknown
                .entry((dir, mask_details(&r.tx.details)))
                .or_default() += 1;
        }
    }
    let mut per_category: Vec<_> = cats.into_iter().collect();
    per_category.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut unidentified: Vec<_> = unknown
        .into_iter()
        .map(|((direction, wording), count)| Unidentified {
            direction,
            wording,
            count,
        })
        .collect();
    unidentified.sort_by(|a, b| b.count.cmp(&a.count).then(a.wording.cmp(&b.wording)));
    UnidentifiedSummary {
        per_category,
        per_kind: kinds.into_iter().collect(),
        unidentified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_numbers_names_and_tail() {
        assert_eq!(
            mask_details("Customer Transfer to - 2547****000 TEST PERSON ONE"),
            "Customer Transfer to NAME"
        );
        assert_eq!(
            mask_details("Pay Bill to 888880 - TEST UTILITY Acc. 12345"),
            "Pay Bill to NAME"
        );
    }

    #[test]
    fn cuts_at_first_reference_or_marker() {
        assert_eq!(
            mask_details("Some New Thing 4567 JANE"),
            "Some New Thing NAME"
        );
        assert_eq!(mask_details("OD Loan Repayment"), "OD Loan Repayment");
        assert_eq!(
            mask_details("Offnet C2B Transfer to 2547***001 Anna Test"),
            "Offnet C2B Transfer to NAME"
        );
    }

    #[test]
    fn glued_markers_and_title_case_names_are_masked() {
        // The statement prints "MPesato" with no space; names are Title-case here.
        let m = mask_details("Customer Transfer Fuliza MPesato - 2547***001 Zed Madeup");
        assert_eq!(m, "Customer Transfer Fuliza MPesato NAME");
        let m = mask_details("Customer Transfer Fuliza MPesato - Zed Madeup");
        assert_eq!(m, "Customer Transfer Fuliza MPesato NAME");
        let m = mask_details(
            "Receive International Transfer From 123456 - Zed Madeup Original conversation ID is AB1234",
        );
        assert_eq!(m, "Receive International Transfer From NAME");
        for bad in ["Zed", "Madeup", "2547"] {
            assert!(!m.contains(bad));
        }
    }

    #[test]
    fn marker_glued_to_next_word_is_cut() {
        assert_eq!(
            mask_details("Small Business Payment toCustomer via Zed Madeup from Zed Madeup"),
            "Small Business Payment NAME"
        );
    }

    #[test]
    fn output_never_contains_digits() {
        let m = mask_details("Odd Row 0712345678 at 2024-01-01 Ref A1B2C3");
        assert!(!m.chars().any(|c| c.is_ascii_digit()), "{m}");
    }
}
