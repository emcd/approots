//! Single-threaded probe for the from-process independence
//! test (`harness = false`). This binary IS the test: both
//! `cargo test` and nextest discover and execute it directly,
//! so no caller spawns a sibling binary (whose location and
//! freshness would otherwise need runner-specific wiring).
//!
//! Captures the process environment, then mutates one variable
//! in this main thread — the only thread this process runs —
//! and proves resolution against the captured copy still
//! observes the construction-time value. Linux-only evidence;
//! other platforms list no tests and compile a no-op main.

/// The sole test this harness reports to `--list` queries.
#[cfg(target_os = "linux")]
const TEST_NAME: &str =
    "from_process_copy_is_independent_of_later_live_changes";

#[cfg(target_os = "linux")]
fn main() {
    // Test runners enumerate harness=false binaries with
    // `--list`; answer with the one test this main performs,
    // in libtest's listing format, so nextest discovers it
    // exactly like a libtest case. Any other invocation
    // (a filter naming the test, or no arguments at all under
    // plain `cargo test`) runs the probe itself.
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--list") {
        // Libtest listing format (`name: test` per line), which
        // nextest parses even though it asks for terse output.
        // The `--ignored` enumeration must come back empty:
        // this harness has no ignored tests, and re-listing the
        // test there would mark it ignored (skipped) in nextest.
        if !args.iter().any(|arg| arg == "--ignored") {
            println!("{TEST_NAME}: test");
        }
        return;
    }
    // Self-contained fixture: establish the construction-time
    // value ourselves so plain `cargo test` execution (no
    // parent-provided environment) runs the same evidence.
    // SAFETY: `harness = false` main runs on the process's main
    // thread and this program starts no other threads, so no
    // concurrent environment access exists in this process.
    unsafe {
        std::env::set_var("XDG_STATE_HOME", "/constructed/state");
    }
    let environment = approots::Environment::from_process();
    // SAFETY: same single-threaded main as above.
    unsafe {
        std::env::set_var("XDG_STATE_HOME", "/later/live");
    }
    let root = approots::platform_root_with_environment(
        "fixture-app",
        approots::DirectoryClass::State,
        Some(&environment),
    )
    .expect("from-process supplied root");
    assert_eq!(
        root.path,
        std::path::PathBuf::from("/constructed/state/fixture-app")
    );
    assert_eq!(root.provenance, approots::Provenance::SysvarUserDirectory);
    println!("probe-ok");
}

#[cfg(not(target_os = "linux"))]
fn main() {}
