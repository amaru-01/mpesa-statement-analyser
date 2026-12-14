use anyhow::{Context, Result};
use serde::Deserialize;

use crate::model::{Classified, Kind, Transaction};
use regex::Regex;
use std::sync::OnceLock;

pub const DEFAULT_RULES: &str = include_str!("../../../rules/default.toml");

#[derive(Debug, Deserialize, Default, Clone)]
pub struct Keywords {
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct FeeRules {
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Details containing any of these are never fees (e.g. "recharge" contains "charge").
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct FulizaRules {
    #[serde(default)]
    pub draw: Vec<String>,
    #[serde(default)]
    pub repay: Vec<String>,
    #[serde(default)]
    pub fee_markers: Vec<String>,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    In,
    Out,
    #[default]
    Any,
}

#[derive(Debug, Deserialize, Clone)]
pub struct CategoryRule {
    pub name: String,
    #[serde(default)]
    pub direction: Direction,
    pub keywords: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Rules {
    #[serde(default)]
    pub fees: FeeRules,
    #[serde(default)]
    pub fuliza: FulizaRules,
    #[serde(default)]
    pub reversals: Keywords,
    #[serde(default, rename = "category")]
    pub categories: Vec<CategoryRule>,
}

fn any(hay: &str, needles: &[String]) -> bool {
    needles
        .iter()
        .any(|n| !n.is_empty() && hay.contains(&n.to_lowercase()))
}

impl Rules {
    pub fn default_rules() -> Self {
        Self::from_toml(DEFAULT_RULES).expect("built-in rules are valid")
    }

    pub fn from_toml(s: &str) -> Result<Self> {
        toml::from_str(s).context("invalid rules file")
    }

    pub fn is_fuliza_fee(&self, details: &str) -> bool {
        any(&details.to_lowercase(), &self.fuliza.fee_markers)
    }

    pub fn classify(&self, tx: Transaction) -> Classified {
        let d = tx.details.to_lowercase();
        let outgoing = tx.withdrawn > tx.paid_in;

        let kind = if any(&d, &self.reversals.keywords) {
            Kind::Reversal
        } else if !outgoing && any(&d, &self.fuliza.draw) {
            Kind::FulizaDraw
        } else if outgoing && any(&d, &self.fuliza.repay) {
            Kind::FulizaRepay
        } else if outgoing && any(&d, &self.fees.keywords) && !any(&d, &self.fees.exclude) {
            Kind::Fee
        } else if outgoing {
            Kind::Spend
        } else {
            Kind::Income
        };

        let category = match kind {
            Kind::Fee => "Fees".to_string(),
            Kind::FulizaDraw | Kind::FulizaRepay => "Fuliza".to_string(),
            Kind::Reversal => "Reversal".to_string(),
            Kind::Spend | Kind::Income => {
                let want = if kind == Kind::Spend {
                    Direction::Out
                } else {
                    Direction::In
                };
                self.categories
                    .iter()
                    .find(|c| {
                        (c.direction == Direction::Any || c.direction == want)
                            && any(&d, &c.keywords)
                    })
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| {
                        if kind == Kind::Spend {
                            "Uncategorised"
                        } else {
                            "Other income"
                        }
                        .to_string()
                    })
            }
        };

        let counterparty = counterparty(&tx.details);
        Classified {
            tx,
            kind,
            category,
            counterparty,
        }
    }
}

/// Who the money went to / came from, taken after the last "to" / "from" / "at".
pub fn counterparty(details: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    static GLUED: OnceLock<Regex> = OnceLock::new();
    let re = R.get_or_init(|| Regex::new(r"(?i)^.*\b(?:to|from|at)\b\s*-?\s*(.+)$").unwrap());
    // Statements print "2547***123NAME" with no space between number and name.
    let glued = GLUED.get_or_init(|| Regex::new(r"(\*{3}\d{3})([A-Za-z])").unwrap());
    let details = glued.replace_all(details, "$1 $2");
    re.captures(&details)
        .map(|c| c[1].trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| details.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rules_parse() {
        assert!(!Rules::default_rules().categories.is_empty());
    }

    #[test]
    fn counterparty_uses_last_marker() {
        assert_eq!(
            counterparty("Customer Payment to Small Business to - 2547****000 TEST SHOP"),
            "2547****000 TEST SHOP"
        );
        assert_eq!(counterparty("Airtime Purchase"), "Airtime Purchase");
    }
}
