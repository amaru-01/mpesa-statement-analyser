//! Password-protected PDF → text, fully in memory. Nothing is written to disk
//! and no network access is involved.

use anyhow::{Context, Result, bail};
use lopdf::{Document, Error as PdfError, LoadOptions};

pub enum Opened {
    Text(String),
    /// The file is encrypted and the supplied password did not unlock it.
    NeedsPassword,
}

pub fn extract_text(bytes: &[u8], password: &str) -> Result<Opened> {
    let doc = match Document::load_mem_with_options(bytes, LoadOptions::with_password(password)) {
        Ok(d) => d,
        Err(PdfError::InvalidPassword) => return Ok(Opened::NeedsPassword),
        Err(e) => return Err(e).context("could not read PDF"),
    };
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    if pages.is_empty() {
        bail!("PDF has no pages");
    }
    let mut text = String::new();
    for p in pages {
        // A page that fails to decode is skipped; the balance check will flag gaps.
        if let Ok(t) = doc.extract_text(&[p]) {
            text.push_str(&t);
            text.push('\n');
        }
    }
    Ok(Opened::Text(text))
}
