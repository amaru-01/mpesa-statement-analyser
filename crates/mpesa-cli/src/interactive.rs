//! Prompt-driven mode for launches with no arguments (double-clicking the exe on
//! Windows). The window would otherwise close before an error could be read.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

/// Turn what the user typed or dragged into the window into a plain path string:
/// trims whitespace, drops a leading PowerShell `& ` and any surrounding quotes.
pub fn clean_path(raw: &str) -> String {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix("& ") {
        s = rest.trim_start();
    }
    loop {
        let unquoted = [('"', '"'), ('\'', '\'')]
            .iter()
            .find_map(|&(o, c)| s.strip_prefix(o).and_then(|r| r.strip_suffix(c)));
        match unquoted {
            Some(inner) => s = inner.trim(),
            None => return s.to_string(),
        }
    }
}

/// Where the HTML report goes: next to the statement, `<name>-report.html`.
pub fn report_path(pdf: &Path) -> PathBuf {
    let stem = pdf
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "statement".into());
    pdf.with_file_name(format!("{stem}-report.html"))
}

/// Read one line from stdin after showing `prompt`. Fails on end of input.
fn read_line(prompt: &str) -> io::Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "no input received",
        ));
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

pub fn prompt_path() -> io::Result<String> {
    read_line("Statement PDF (drag the file into this window, then press Enter): ")
        .map(|s| clean_path(&s))
}

/// Ask for a secret without echoing it. Falls back to a plain line when stdin is
/// not a terminal (piped input, tests).
pub fn prompt_secret(prompt: &str) -> io::Result<String> {
    if io::stdin().is_terminal() {
        rpassword::prompt_password(prompt)
    } else {
        read_line(prompt)
    }
}

/// Wait for Enter so the window stays readable. Never fails.
pub fn pause() {
    print!("\nPress Enter to close this window...");
    let _ = io::stdout().flush();
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_quotes_and_whitespace() {
        assert_eq!(
            clean_path(r#"  "C:\Users\me\a b.pdf"  "#),
            r"C:\Users\me\a b.pdf"
        );
        assert_eq!(clean_path("'C:\\x\\s.pdf'\r\n"), "C:\\x\\s.pdf");
        assert_eq!(clean_path(r#"& 'C:\x\s.pdf'"#), r"C:\x\s.pdf");
        assert_eq!(clean_path(r#"""C:\x.pdf"""#), r"C:\x.pdf");
        assert_eq!(clean_path(r"C:\plain.pdf"), r"C:\plain.pdf");
        assert_eq!(clean_path("  "), "");
    }

    #[test]
    fn keeps_inner_quotes() {
        assert_eq!(clean_path(r#""it's.pdf""#), "it's.pdf");
    }

    #[test]
    fn report_goes_next_to_statement() {
        assert_eq!(
            report_path(Path::new("dir/stmt.pdf")),
            Path::new("dir/stmt-report.html")
        );
        assert_eq!(
            report_path(Path::new("stmt")),
            Path::new("stmt-report.html")
        );
    }
}
