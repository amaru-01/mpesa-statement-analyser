use chrono::NaiveDateTime;
use rust_decimal::Decimal;

/// One row of the "Detailed Statement" table.
#[derive(Debug, Clone, PartialEq)]
pub struct Transaction {
    pub receipt: String,
    pub time: NaiveDateTime,
    pub details: String,
    pub status: String,
    /// Always >= 0.
    pub paid_in: Decimal,
    /// Always >= 0 (the statement prints it negative).
    pub withdrawn: Decimal,
    pub balance: Decimal,
}

impl Transaction {
    pub fn is_completed(&self) -> bool {
        self.status.eq_ignore_ascii_case("completed")
    }
}

/// What a row *is*, independent of the editable spending category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Income,
    Spend,
    Fee,
    FulizaDraw,
    FulizaRepay,
    Reversal,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Income => "income",
            Kind::Spend => "spend",
            Kind::Fee => "fee",
            Kind::FulizaDraw => "fuliza_draw",
            Kind::FulizaRepay => "fuliza_repay",
            Kind::Reversal => "reversal",
        }
    }
}

/// A completed transaction after classification.
#[derive(Debug, Clone)]
pub struct Classified {
    pub tx: Transaction,
    pub kind: Kind,
    pub category: String,
    pub counterparty: String,
}
