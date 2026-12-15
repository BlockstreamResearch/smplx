const SLOW_TEST_ENV: &str = "RUN_BINDINGS_TESTS";

#[test]
fn bindings() {
    if std::env::var(SLOW_TEST_ENV).is_err() {
        eprintln!("Set '{SLOW_TEST_ENV}' to true in order to run a test");
        return;
    }

    // The cases include their `.simf` files by `../../../../`, from `<workspace>/target/tests/trybuild/<crate>`
    // SAFETY: the binary has no other test, so no other thread reads the environment
    unsafe { std::env::set_var("CARGO_TARGET_DIR", concat!(env!("CARGO_MANIFEST_DIR"), "/../../target")) };

    let tests = trybuild::TestCases::new();
    tests.pass("tests/bindings/*.rs");
}
