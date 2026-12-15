use anyhow::{Context, Result, bail};
use clap::Parser;
use comfy_table::{Table, presets::UTF8_FULL_CONDENSED};
use mpesa_core::fmt::money;
use mpesa_core::{Report, Rules, analyse, export, html, parser, pdf};
use rust_decimal::Decimal;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

mod interactive;

/// Analyse an M-Pesa statement locally. Nothing is uploaded; the PDF password is
/// typed here and never stored.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// The statement PDF (or a .txt file with `--text`).
    file: Option<PathBuf>,
    /// Categorisation rules (TOML). Defaults to the built-in rules.
    #[arg(long)]
    rules: Option<PathBuf>,
    /// Write transactions/categories/monthly/recipients CSV files into this folder.
    #[arg(long, value_name = "DIR")]
    export: Option<PathBuf>,
    /// How many top recipients to show.
    #[arg(long, default_value_t = 10)]
    top: usize,
    /// Treat FILE as already-extracted statement text instead of a PDF.
    #[arg(long)]
    text: bool,
    /// Write a self-contained offline HTML report (charts) to this file.
    #[arg(long, value_name = "FILE")]
    html: Option<PathBuf>,
    /// Debug: write the raw extracted text to this file (must be inside a folder named
    /// `my-statements`, which git ignores). Contains personal data: never share it.
    #[arg(long, value_name = "FILE")]
    dump_text: Option<PathBuf>,
    /// Print only masked information about rows the rules could not identify (digits
    /// as #, names as NAME, no amounts or codes) plus row counts per category, so the
    /// output is safe to paste when asking for new rules. Prints no other report.
    #[arg(long, conflicts_with_all = ["html", "export", "dump_text"])]
    show_unidentified: bool,
    /// With --show-unidentified: write that masked output to this plain UTF-8 file (inside
    /// a folder named `my-statements`) instead of printing it. Check it before sharing.
    #[arg(long, value_name = "FILE", requires = "show_unidentified")]
    output: Option<PathBuf>,
    /// Print the built-in rules (to copy and edit) and exit.
    #[arg(long)]
    print_default_rules: bool,
}

type Ask<'a> = &'a dyn Fn(&str) -> std::io::Result<String>;

fn load_text(cli: &Cli, file: &PathBuf, first_pw: String, ask: Ask) -> Result<String> {
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    if cli.text {
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    // Try without a password first (unlocked statements); only prompt if needed.
    let mut pw = first_pw;
    for attempt in 0..3 {
        match pdf::extract_text(&bytes, &pw)? {
            pdf::Opened::Text(t) => return Ok(t),
            pdf::Opened::NeedsPassword => {
                if attempt > 0 {
                    eprintln!("Wrong password, try again.");
                }
                pw = ask("PDF password (hidden, used only on this computer): ")?;
            }
        }
    }
    bail!("could not unlock the PDF with the password given")
}

fn table(header: &[&str]) -> Table {
    let mut t = Table::new();
    t.load_preset(UTF8_FULL_CONDENSED).set_header(header);
    t
}

fn print_report(r: &Report, top: usize) {
    if let Some((a, b)) = r.period {
        println!(
            "Period: {} → {}",
            a.format("%Y-%m-%d"),
            b.format("%Y-%m-%d")
        );
    }
    println!(
        "{} completed transactions ({} not completed ignored)\nMoney in {}   Money out {}\n",
        r.rows.len(),
        r.ignored_not_completed,
        money(r.total_in),
        money(r.total_out)
    );

    let total_spend: Decimal = r.spending.iter().map(|(_, t)| t.amount).sum();
    let mut t = table(&["Spending by category", "Count", "Amount", "%"]);
    for (name, v) in &r.spending {
        let pct = if total_spend.is_zero() {
            Decimal::ZERO
        } else {
            v.amount * Decimal::from(100) / total_spend
        };
        t.add_row([
            name.clone(),
            v.count.to_string(),
            money(v.amount),
            format!("{:.1}", pct),
        ]);
    }
    println!("{t}\n");

    let mut t = table(&["Month", "In", "Out", "Net", "Fees", "Fuliza drawn"]);
    for (m, v) in &r.months {
        t.add_row([
            m.clone(),
            money(v.money_in),
            money(v.money_out),
            money(v.money_in - v.money_out),
            money(v.fees),
            money(v.fuliza_drawn),
        ]);
    }
    println!("{t}\n");

    let mut t = table(&["Top recipients", "Count", "Amount"]);
    for (name, v) in r.recipients.iter().take(top) {
        t.add_row([name.clone(), v.count.to_string(), money(v.amount)]);
    }
    println!("{t}\n");

    let spent_and_fees = total_spend + r.fees.amount;
    let fee_pct = if spent_and_fees.is_zero() {
        Decimal::ZERO
    } else {
        r.fees.amount * Decimal::from(100) / spent_and_fees
    };
    println!(
        "Fees paid: {} over {} charges ({:.2}% of money out)",
        money(r.fees.amount),
        r.fees.count,
        fee_pct
    );
    let f = &r.fuliza;
    println!(
        "Fuliza: drawn {} ({}×), repaid {} ({}×), Fuliza fees {}; used in {} month(s)",
        money(f.drawn.amount),
        f.drawn.count,
        money(f.repaid.amount),
        f.repaid.count,
        money(f.fees.amount),
        f.months_used.len()
    );
    let c = &r.balance_check;
    if c.rows_checked > 0 {
        if c.mismatches == 0 {
            println!(
                "Balance check: all balances reconcile ✔ ({} checks)",
                c.rows_checked
            );
        } else {
            println!(
                "Balance check: {} of {} checks FAILED — some rows may be missing or misread",
                c.mismatches, c.rows_checked
            );
        }
    }
    if let Some(s) = &r.summary_check {
        if s.matches() {
            println!("Summary check: totals match the statement's own SUMMARY table ✔");
        } else {
            println!(
                "Summary check: statement says in {} / out {}, we parsed in {} / out {} — rows may be missing or misread",
                money(s.stated_in),
                money(s.stated_out),
                money(s.parsed_in),
                money(s.parsed_out)
            );
        }
    }
    if !r.skipped_rows.is_empty() {
        println!(
            "Warning: {} row(s) could not be read: {}",
            r.skipped_rows.len(),
            r.skipped_rows.join(", ")
        );
    }
}

fn unidentified_text(report: &Report) -> String {
    let s = mpesa_core::mask::summarise(&report.rows);
    let mut out = format!(
        "{} completed rows, {} not completed ignored, {} unreadable\n",
        report.rows.len(),
        report.ignored_not_completed,
        report.skipped_rows.len()
    );
    let mut t = table(&["Category", "Rows"]);
    for (name, n) in &s.per_category {
        t.add_row([name.clone(), n.to_string()]);
    }
    out += &format!("\n{t}\n");
    let mut t = table(&["Kind", "Rows"]);
    for (name, n) in &s.per_kind {
        t.add_row([name.to_string(), n.to_string()]);
    }
    out += &format!("\n{t}\n");
    if s.unidentified.is_empty() {
        out += "\nNo unidentified rows: every row matched a category rule.\n";
        return out;
    }
    let mut t = table(&["Unidentified wording (masked)", "Direction", "Rows"]);
    for u in &s.unidentified {
        t.add_row([
            u.wording.clone(),
            u.direction.to_string(),
            u.count.to_string(),
        ]);
    }
    out += &format!("\n{t}\n");
    out
}

/// Only `my-statements` (git-ignored) may receive files derived from a statement.
fn inside_my_statements(p: &std::path::Path) -> bool {
    std::fs::canonicalize(p.parent().unwrap_or(std::path::Path::new(".")))
        .map(|d| d.components().any(|c| c.as_os_str() == "my-statements"))
        .unwrap_or(false)
}

fn run(cli: Cli, first_pw: String, ask: Ask) -> Result<()> {
    if cli.print_default_rules {
        print!("{}", mpesa_core::rules::DEFAULT_RULES);
        return Ok(());
    }
    let Some(file) = cli.file.clone() else {
        bail!("give a statement file (see --help)")
    };
    let rules = match &cli.rules {
        Some(p) => Rules::from_toml(
            &std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?,
        )?,
        None => Rules::default_rules(),
    };
    let text = load_text(&cli, &file, first_pw, ask)?;
    if let Some(p) = &cli.dump_text {
        if !inside_my_statements(p) {
            bail!("--dump-text must write inside a folder named my-statements (it is gitignored)");
        }
        std::fs::write(p, &text)?;
        eprintln!(
            "Raw text written to {} (contains personal data; keep it local)",
            p.display()
        );
    }
    let parsed = parser::parse_statement_text(&text);
    if parsed.transactions.is_empty() {
        bail!(
            "no transactions found; is this an M-Pesa detailed statement? (debug with --dump-text my-statements/dump.txt)"
        );
    }
    let mut report = analyse(parsed.transactions, parsed.skipped, &rules);
    if let Some(t) = parsed.summary_total {
        report.check_summary(t);
    }
    if cli.show_unidentified {
        let text = unidentified_text(&report);
        match &cli.output {
            Some(p) => {
                if !inside_my_statements(p) {
                    bail!(
                        "--output must write inside a folder named my-statements (it is gitignored)"
                    );
                }
                std::fs::write(p, text)?;
                println!("Masked output written to {} (plain UTF-8)", p.display());
            }
            None => print!("{text}"),
        }
        return Ok(());
    }
    print_report(&report, cli.top);
    if let Some(p) = &cli.html {
        std::fs::write(p, html::render(&report))?;
        println!(
            "\nHTML report written to {} (contains personal data; keep it private)",
            p.display()
        );
    }
    if let Some(dir) = &cli.export {
        export::write_all(&report, dir)?;
        println!("\nCSV files written to {}", dir.display());
    }
    Ok(())
}

/// No arguments (double-click): ask for the file and code, write an HTML report next
/// to the statement, and always wait for Enter so the window can be read.
fn interactive_run() -> Result<()> {
    println!("M-Pesa statement analyser: everything stays on this computer.\n");
    let path = interactive::prompt_path()?;
    if path.is_empty() {
        bail!("no file given");
    }
    let file = PathBuf::from(path);
    let code = interactive::prompt_secret(
        "Statement code (the PDF password; hidden as you type; Enter if none): ",
    )?;
    let html = interactive::report_path(&file);
    let args: Vec<OsString> = vec![
        "mpesa-analyser".into(),
        "--html".into(),
        html.clone().into(),
        "--".into(),
        file.into(),
    ];
    println!();
    run(
        Cli::try_parse_from(args)?,
        code,
        &interactive::prompt_secret,
    )
}

fn main() -> ExitCode {
    if std::env::args_os().len() <= 1 {
        let code = match interactive_run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("\nError: {e:#}");
                ExitCode::FAILURE
            }
        };
        interactive::pause();
        return code;
    }
    match run(Cli::parse(), String::new(), &|p| {
        rpassword::prompt_password(p)
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e:?}");
            ExitCode::FAILURE
        }
    }
}
