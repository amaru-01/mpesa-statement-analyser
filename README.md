# mpesa-analyser

Understand where your money goes, from your own M-Pesa statement. One small Rust
program, **fully offline**: your statement and its password never leave your computer.

It reads the Safaricom M-Pesa statement PDF (including password-locked ones) and shows:

- spending by category
- money in and out, month by month
- top recipients
- transaction fees paid
- Fuliza use (drawn, repaid, fees, months used)
- an offline HTML report with charts
- CSV export of everything

## Install

**Download (no Rust needed), once the first version is released:** grab the file for your system from the
[Releases page](https://github.com/amaru-01/mpesa-statement-analyser/releases), unpack it and run
`mpesa-analyser` from a terminal, or on Windows just double-click `mpesa-analyser.exe`: it asks for
the PDF (drag the file into the window) and the statement code, writes `<name>-report.html` next to
the PDF, and waits for Enter before closing. Check the download against `SHA256SUMS.txt` if you like.

| System | File |
|---|---|
| Windows | `mpesa-analyser-<version>-x86_64-pc-windows-msvc.zip` |
| macOS (Apple silicon: M1 and later) | `…-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `…-x86_64-apple-darwin.tar.gz` |
| Linux | `…-x86_64-unknown-linux-gnu.tar.gz` |

> **macOS warning:** the binaries are not signed or notarised, so macOS may say it "cannot be
> opened because the developer cannot be verified". After unpacking, run
> `xattr -d com.apple.quarantine ./mpesa-analyser` once (or right-click → Open). Windows
> SmartScreen may also warn: choose *More info → Run anyway*. If you'd rather not trust a
> download, build it yourself (below); the source is short.

**Build from source** (needs [Rust](https://rustup.rs)):

```sh
git clone https://github.com/amaru-01/mpesa-statement-analyser
cd mpesa-statement-analyser
cargo build --release     # binary: target/release/mpesa-analyser
```

## Use

```sh
mpesa-analyser statement.pdf
```

If the PDF is locked you are asked for the password in the terminal (hidden, never
stored, never sent anywhere). There is deliberately no `--password` flag, so it can't
end up in your shell history.

```sh
mpesa-analyser statement.pdf --html report.html  # offline page with charts
mpesa-analyser statement.pdf --export out/       # also write CSV files into out/
mpesa-analyser statement.pdf --top 25            # more recipients
mpesa-analyser statement.pdf --rules my.toml     # your own categories
mpesa-analyser --print-default-rules > my.toml   # start from the built-in rules
mpesa-analyser statement.pdf --show-unidentified --output my-statements/unidentified.txt   # masked list of rows no rule matched; check it before sharing
```

![HTML report, generated from fake sample data](docs/report-screenshot.png)

*The `--html` report (this one is made from the fake fixture in `tests/fixtures/`). It is a single
file with inline charts: no scripts, no external requests, works offline. It contains your
recipients' names and numbers, so keep it private.* A live example:
[`docs/sample-report.html`](docs/sample-report.html).

`--export` writes `transactions.csv`, `categories.csv`, `monthly.csv`, `recipients.csv`.
Text cells that begin with `= + - @` are prefixed with `'` so spreadsheets never run them as formulas.

## In the browser (no install)

**https://amaru-01.github.io/mpesa-statement-analyser/**: drop the PDF, type its password and get the
same report, with CSV downloads. The analysis runs in your browser tab through WebAssembly; the page
has a Content-Security-Policy that forbids connections to any other site, so your statement and
password cannot be sent anywhere (you can also switch off your internet first). Add `#sample` to the
address to see it with fake data.

Run it locally (needs Rust plus `rustup target add wasm32-unknown-unknown` and
`cargo install wasm-bindgen-cli --version 0.2.130 --locked`):

```sh
bash scripts/build-web.sh
python -m http.server 8080 --directory site   # then open http://localhost:8080
```

## Editing the categories

Rules are plain TOML ([`rules/default.toml`](rules/default.toml)). Each rule is a name
plus keywords matched (case-insensitive, "contains") against the row's *Details*. The
first matching rule wins, so put specific rules above general ones:

```toml
[[category]]
name = "Rent"
direction = "out"          # "out", "in" or "any"
keywords = ["house rent", "landlord"]
```

The same file controls which rows count as fees and as Fuliza draws/repayments.

## How the numbers are defined

- Only rows with status **Completed** are counted.
- **Money in** excludes Fuliza draws (borrowed, not income). **Money out** excludes Fuliza
  repayments (settling a loan, not spending) but includes fees.
- Amounts use exact decimals, never floats.
- **Checks**: balances must follow row by row (rows with the same timestamp may be in any
  order), and the paid-in / paid-out totals must equal the statement's SUMMARY. If rows were
  misread or are missing, the report says so instead of quietly showing wrong totals.

## Privacy

No network code, no telemetry, no temp files. `*.pdf` and export folders are in
`.gitignore`. **Never commit a real statement.** The only fixture in this repo
(`tests/fixtures/`) is synthetic: fake names, fake numbers, fake receipts.

## Status and limits

- Tested against one real statement layout (one cell per line, a signed amount plus balance
  per row) and a synthetic copy of it. Older layouts with separate Paid In / Withdrawn columns
  are also handled but only tested on synthetic data. Safaricom's wording and layout change
  over time. If your numbers look off, the two built-in checks will usually say so: every balance
  must follow from the previous one, and totals must match the statement's own SUMMARY `TOTAL:`.
  Please open an issue describing the problem *without* pasting real details.
- Debugging a layout: `--dump-text my-statements/dump.txt` saves the raw extracted text (only
  inside a folder named `my-statements`, which git ignores). It contains personal data: never
  share it. Edit it into a fake copy if you want to report a bug.
- Scanned/image-only PDFs are not supported (no OCR).

## Development

```sh
cargo test --workspace
cargo run -p mpesa-core --example make_fixture   # rebuild the synthetic locked PDF (password: test1234)
```

Layout: `crates/mpesa-core` (parsing, rules, analysis, export), `crates/mpesa-cli`
(the binary), `crates/mpesa-web` (browser build), `rules/default.toml`, `tests/fixtures` (synthetic only).
`crates/mpesa-web` is the WebAssembly wrapper; `web/` is the page.

## Licence

MIT, see [LICENSE](LICENSE). Not affiliated with Safaricom. M-Pesa is a trademark of its owner.
