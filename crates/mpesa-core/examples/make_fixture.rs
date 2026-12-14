//! Regenerates tests/fixtures/synthetic_statement.pdf (password: test1234) from the .txt fixture.
//! Run: cargo run -p mpesa-core --example make_fixture
#[path = "../tests/support/mod.rs"]
mod support;

fn main() {
    let text = std::fs::read_to_string("tests/fixtures/synthetic_statement.txt").unwrap();
    std::fs::write(
        "tests/fixtures/synthetic_statement.pdf",
        support::build_pdf(&text, Some("test1234")),
    )
    .unwrap();
    println!("wrote tests/fixtures/synthetic_statement.pdf (password test1234)");
}
