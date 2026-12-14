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
