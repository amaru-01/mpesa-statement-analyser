use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mpesa-analyser"))
}

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/synthetic_statement.txt"
);

#[test]
fn analyses_text_fixture_and_exports_csv() {
    let dir = std::env::temp_dir().join(format!("mpesa-cli-{}", std::process::id()));
    let out = bin()
        .args([FIXTURE, "--text", "--export"])
        .arg(&dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("Sent to people"));
    assert!(stdout.contains("Fees paid: 110.00"));
    assert!(stdout.contains("Fuliza: drawn 1,000.00"));
    assert!(stdout.contains("all balances reconcile"));
    assert!(dir.join("monthly.csv").exists());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn prints_default_rules() {
    let out = bin().arg("--print-default-rules").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("[[category]]"));
}

#[test]
fn writes_html_report() {
    let f = std::env::temp_dir().join(format!("mpesa-report-{}.html", std::process::id()));
    let out = bin()
        .args([FIXTURE, "--text", "--html"])
        .arg(&f)
        .output()
        .unwrap();
    assert!(out.status.success());
    let h = std::fs::read_to_string(&f).unwrap();
    assert!(h.contains("M-Pesa statement report"));
    std::fs::remove_file(f).ok();
}

const PDF: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/synthetic_statement.pdf"
);

/// Run with no arguments, feeding `input` to stdin (the double-click path).
fn interactive(input: &str) -> std::process::Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = bin()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn no_args_prompts_writes_report_and_waits() {
    let dir = std::env::temp_dir().join(format!("mpesa-interactive-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pdf = dir.join("my statement.pdf");
    std::fs::copy(PDF, &pdf).unwrap();
    // Quoted path, as dragging a file into the window produces; then the code; then Enter.
    let out = interactive(&format!("\"{}\"\ntest1234\n\n", pdf.display()));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report = dir.join("my statement-report.html");
    assert!(report.exists(), "{stdout}");
    assert!(stdout.contains("my statement-report.html"));
    assert!(stdout.contains("Press Enter to close"));
    assert!(!stdout.contains("test1234"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn no_args_error_still_waits_for_enter() {
    let out = interactive("no-such-file.pdf\n\n\n");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(stderr.contains("cannot read"), "{stderr}");
    assert!(stdout.contains("Press Enter to close"));
}

#[test]
fn no_args_wrong_code_fails_then_waits() {
    let dir = std::env::temp_dir().join(format!("mpesa-badcode-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pdf = dir.join("s.pdf");
    std::fs::copy(PDF, &pdf).unwrap();
    let out = interactive(&format!(
        "{}\nwrong\nwrong\nwrong\nwrong\n\n",
        pdf.display()
    ));
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Press Enter to close"));
    assert!(!dir.join("s-report.html").exists());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn with_args_error_does_not_pause() {
    let out = bin().arg("no-such-file.pdf").output().unwrap();
    assert!(!out.status.success());
    assert!(!String::from_utf8_lossy(&out.stdout).contains("Press Enter"));
}

#[test]
fn show_unidentified_prints_only_masked_wording() {
    let dir = std::env::temp_dir().join(format!("mpesa-cli-unid-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("rows.txt");
    std::fs::write(
        &file,
        "TST2000001 2024-06-02 10:00:00 Brand New Wording 4455 TESTPERSON Completed 0.00 -123.45 800.00\n\
         TST2000002 2024-06-02 11:00:00 Funds received from - 2547****009 TEST SENDER Completed 77.00 0.00 877.00\n",
    )
    .unwrap();
    let out = bin()
        .arg(&file)
        .args(["--text", "--show-unidentified"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}");
    assert!(stdout.contains("Uncategorised (out)"));
    assert!(stdout.contains("Brand New Wording NAME"));
    for leaked in [
        "TESTPERSON",
        "TEST SENDER",
        "TST2000001",
        "123.45",
        "4455",
        "877.00",
    ] {
        assert!(!stdout.contains(leaked), "leaked {leaked}: {stdout}");
    }
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn output_file_is_utf8_and_only_inside_my_statements() {
    let base = std::env::temp_dir().join(format!("mpesa-cli-out-{}", std::process::id()));
    let safe = base.join("my-statements");
    std::fs::create_dir_all(&safe).unwrap();
    let file = base.join("rows.txt");
    std::fs::write(
        &file,
        "TST3000001 2024-06-02 10:00:00 Customer Transfer Fuliza MPesato - 2547***001 Zed Madeup Completed 0.00 -5.00 800.00\n",
    )
    .unwrap();
    let ok = bin()
        .arg(&file)
        .args(["--text", "--show-unidentified", "--output"])
        .arg(safe.join("u.txt"))
        .output()
        .unwrap();
    assert!(ok.status.success());
    let body = std::fs::read_to_string(safe.join("u.txt")).unwrap();
    assert!(body.contains("Sent to people"));
    for leaked in ["Zed", "Madeup", "2547", "TST3000001"] {
        assert!(!body.contains(leaked), "leaked {leaked}");
    }
    let bad = bin()
        .arg(&file)
        .args(["--text", "--show-unidentified", "--output"])
        .arg(base.join("u.txt"))
        .output()
        .unwrap();
    assert!(!bad.status.success());
    std::fs::remove_dir_all(base).ok();
}
