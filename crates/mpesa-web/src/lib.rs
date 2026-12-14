//! Browser entry point. The page hands over the PDF bytes and password; everything
//! runs inside the user's browser tab and nothing is sent anywhere.

use mpesa_core::{Rules, analyse, export, html, parser, pdf};
use wasm_bindgen::prelude::*;

/// Result of analysing a statement. Never throws: check `status()` first.
#[wasm_bindgen]
pub struct Outcome {
    status: String,
    message: String,
    report: String,
    csv: Vec<(&'static str, String)>,
}

#[wasm_bindgen]
impl Outcome {
    /// `"ok"`, `"needs_password"` or `"error"`.
    pub fn status(&self) -> String {
        self.status.clone()
    }
    pub fn message(&self) -> String {
        self.message.clone()
    }
    /// The report body (HTML fragment; all statement text is escaped).
    pub fn report_html(&self) -> String {
        self.report.clone()
    }
    /// A CSV file by name (`transactions.csv`, `categories.csv`, `monthly.csv`, `recipients.csv`).
    pub fn csv(&self, name: &str) -> String {
        self.csv
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, c)| c.clone())
            .unwrap_or_default()
    }
}

fn fail(status: &str, message: impl Into<String>) -> Outcome {
    Outcome {
        status: status.into(),
        message: message.into(),
        report: String::new(),
        csv: Vec::new(),
    }
}

/// Plain-Rust core of [`analyse_statement`], so it can be tested natively.
pub fn run(pdf_bytes: &[u8], password: &str, rules_toml: &str) -> Outcome {
    let rules = if rules_toml.trim().is_empty() {
        Rules::default_rules()
    } else {
        match Rules::from_toml(rules_toml) {
            Ok(r) => r,
            Err(e) => return fail("error", format!("Your rules could not be read: {e:#}")),
        }
    };
    let text = match pdf::extract_text(pdf_bytes, password) {
        Ok(pdf::Opened::Text(t)) => t,
        Ok(pdf::Opened::NeedsPassword) => {
            return fail(
                "needs_password",
                if password.is_empty() {
                    "This statement is locked. Enter its password."
                } else {
                    "That password did not unlock the statement."
                },
            );
        }
        Err(e) => return fail("error", format!("Could not read the PDF: {e:#}")),
    };
    let parsed = parser::parse_statement_text(&text);
    if parsed.transactions.is_empty() {
        return fail(
            "error",
            "No transactions found. Is this an M-Pesa detailed statement PDF?",
        );
    }
    let summary = parsed.summary_total;
    let mut report = analyse(parsed.transactions, parsed.skipped, &rules);
    if let Some(t) = summary {
        report.check_summary(t);
    }
    let csv = match export::all_csv(&report) {
        Ok(c) => c,
        Err(e) => return fail("error", format!("Could not build CSV: {e:#}")),
    };
    Outcome {
        status: "ok".into(),
        message: String::new(),
        report: html::render_body(&report),
        csv,
    }
}

/// Analyse a statement PDF. `rules_toml` may be empty to use the built-in rules.
#[wasm_bindgen]
pub fn analyse_statement(pdf_bytes: &[u8], password: &str, rules_toml: &str) -> Outcome {
    run(pdf_bytes, password, rules_toml)
}

/// The built-in categorisation rules, to show and edit in the page.
#[wasm_bindgen]
pub fn default_rules() -> String {
    mpesa_core::rules::DEFAULT_RULES.to_string()
}

/// The report stylesheet.
#[wasm_bindgen]
pub fn report_css() -> String {
    html::CSS.to_string()
}

#[cfg(test)]
mod tests {
    use super::run;

    const PDF: &[u8] = include_bytes!("../../../tests/fixtures/synthetic_statement.pdf");

    #[test]
    fn locked_pdf_flow() {
        assert_eq!(run(PDF, "", "").status(), "needs_password");
        let wrong = run(PDF, "nope", "");
        assert_eq!(wrong.status(), "needs_password");
        assert!(wrong.message().contains("did not unlock"));
        let ok = run(PDF, "test1234", "");
        assert_eq!(ok.status(), "ok", "{}", ok.message());
        assert!(ok.report_html().contains("Spending by category"));
        assert!(ok.csv("transactions.csv").lines().count() > 20);
        assert!(!ok.report_html().contains("<script"));
    }

    #[test]
    fn bad_input_is_an_error_not_a_panic() {
        assert_eq!(run(b"not a pdf", "", "").status(), "error");
        assert_eq!(run(PDF, "test1234", "this is [not toml").status(), "error");
    }
}
