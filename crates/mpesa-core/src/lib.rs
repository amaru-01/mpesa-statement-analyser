//! Parse and analyse Safaricom M-Pesa statements. Everything runs locally.

pub mod analysis;
pub mod export;
pub mod fmt;
pub mod html;
pub mod mask;
pub mod model;
pub mod parser;
pub mod pdf;
pub mod rules;

pub use analysis::{Report, analyse};
pub use model::{Kind, Transaction};
pub use rules::Rules;
