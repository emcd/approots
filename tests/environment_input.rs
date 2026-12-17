//! Caller-supplied `Environment` inputs: authoritative supplied
//! mode, live-mode parity, and subprocess non-interference.

mod common;

use std::path::PathBuf;

use approots::{
    DirectoryClass, Environment, Provenance, ResolutionError, Resolver,
    platform_root_with_environment,
};
use common::*;

fn supplied(pairs: &[(&str, &str)]) -> Environment {
    let mut environment = Environment::empty();
    for (name, value) in pairs {
        environment = environment.with(*name, *value);
    }
    environment
}

#[cfg(target_os = "linux")]
#[test]
fn supplied_linux_xdg_override_reports_sysvar() {
    let environment = supplied(&[
        ("HOME", "/home/fixture"),
        ("XDG_STATE_HOME", "/supplied/state"),
    ]);
    let root = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::State,
        Some(&environment),
    )
    .expect("supplied platform root");
    assert_eq!(root.path, PathBuf::from("/supplied/state/fixture-app"));
    assert_eq!(root.provenance, Provenance::SysvarUserDirectory);
}

#[test]
fn supplied_empty_environment_resolves_site_tier() {
    // User tier derives nothing from an empty snapshot. Classes
    // with site constants resolve them (Linux/macOS); Windows
    // site rows are input-derived, so they stay unavailable, as
    // does Execution everywhere.
    let expected: [(DirectoryClass, Option<&str>); 6] =
        if cfg!(target_os = "linux") {
            [
                (DirectoryClass::Configuration, Some("/etc/xdg/fixture-app")),
                (DirectoryClass::State, Some("/var/lib/fixture-app")),
                (DirectoryClass::Cache, Some("/var/cache/fixture-app")),
                (DirectoryClass::Data, Some("/usr/local/share/fixture-app")),
                (DirectoryClass::Temporary, Some("/tmp/fixture-app")),
                (DirectoryClass::Execution, None),
            ]
        } else if cfg!(target_os = "macos") {
            [
                (
                    DirectoryClass::Configuration,
                    Some("/Library/Application Support/fixture-app"),
                ),
                (
                    DirectoryClass::State,
                    Some("/Library/Application Support/fixture-app"),
                ),
                (DirectoryClass::Cache, Some("/Library/Caches/fixture-app")),
                (
                    DirectoryClass::Data,
                    Some("/Library/Application Support/fixture-app"),
                ),
                (DirectoryClass::Temporary, Some("/tmp/fixture-app")),
                (DirectoryClass::Execution, None),
            ]
        } else {
            [
                (DirectoryClass::Configuration, None),
                (DirectoryClass::State, None),
                (DirectoryClass::Cache, None),
                (DirectoryClass::Data, None),
                (DirectoryClass::Temporary, None),
                (DirectoryClass::Execution, None),
            ]
        };
    for (class, expected_path) in expected {
        let resolved = platform_root_with_environment(
            "fixture-app",
            class,
            Some(&Environment::empty()),
        );
        match expected_path {
            Some(path) => {
                let root = resolved
                    .unwrap_or_else(|_| panic!("site root for {class:?}"));
                assert_eq!(root.path, PathBuf::from(path), "{class:?}");
                assert_eq!(
                    root.provenance,
                    Provenance::DefaultSiteDirectory,
                    "{class:?}"
                );
            },
            None => assert!(
                matches!(resolved, Err(ResolutionError::Unavailable(_))),
                "expected Unavailable for {class:?}, got {resolved:?}"
            ),
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn supplied_relative_xdg_is_ignored_to_home_default() {
    let environment = supplied(&[
        ("HOME", "/home/fixture"),
        ("XDG_STATE_HOME", "relative/state"),
        ("XDG_CACHE_HOME", ""),
    ]);
    let state = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::State,
        Some(&environment),
    )
    .expect("home-derived state root");
    assert_eq!(
        state.path,
        PathBuf::from("/home/fixture/.local/state/fixture-app")
    );
    assert_eq!(state.provenance, Provenance::DefaultUserDirectory);
    let cache = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::Cache,
        Some(&environment),
    )
    .expect("home-derived cache root");
    assert_eq!(
        cache.path,
        PathBuf::from("/home/fixture/.cache/fixture-app")
    );
}

#[cfg(not(windows))]
#[test]
fn supplied_relative_home_never_propagates() {
    let environment = supplied(&[("HOME", "relative-home")]);
    // Execution has no site form: still unavailable overall.
    let error = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::Execution,
        Some(&environment),
    )
    .expect_err("execution without inputs is unavailable");
    assert!(matches!(error, ResolutionError::Unavailable(_)));
    // Durable classes fall to the site tier instead: the
    // relative home never propagates into a returned path.
    let state = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::State,
        Some(&environment),
    )
    .expect("site state root");
    assert!(state.path.is_absolute());
    assert_eq!(state.provenance, Provenance::DefaultSiteDirectory);
    assert!(
        !state.path.to_string_lossy().contains("relative-home"),
        "relative home leaked into {}",
        state.path.display()
    );
}

#[cfg(target_os = "linux")]
#[test]
fn supplied_non_utf8_xdg_survives_byte_identically() {
    use std::os::unix::ffi::OsStringExt;
    let bytes = b"/supplied/\xff-state".to_vec();
    let environment = Environment::empty().with(
        "XDG_STATE_HOME",
        std::ffi::OsString::from_vec(bytes.clone()),
    );
    let root = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::State,
        Some(&environment),
    )
    .expect("non-UTF8 supplied root");
    let mut expected = std::ffi::OsString::from_vec(bytes);
    expected.push("/fixture-app");
    assert_eq!(root.path.as_os_str(), expected);
    assert_eq!(root.provenance, Provenance::SysvarUserDirectory);
}

#[cfg(windows)]
#[test]
fn supplied_windows_derivation_uses_appdata_keys() {
    let environment =
        supplied(&[("APPDATA", r"C:\Roaming"), ("LOCALAPPDATA", r"C:\Local")]);
    let config = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::Configuration,
        Some(&environment),
    )
    .expect("windows supplied config root");
    assert_eq!(config.path, PathBuf::from(r"C:\Roaming\fixture-app"));
    let state = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::State,
        Some(&environment),
    )
    .expect("windows supplied state root");
    assert_eq!(state.path, PathBuf::from(r"C:\Local\fixture-app"));
    let lowercase = supplied(&[("appdata", r"C:\Roaming")]);
    let error = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::Configuration,
        Some(&lowercase),
    )
    .expect_err(
        "exact-case matching: lowercase appdata must not satisfy APPDATA",
    );
    assert!(matches!(error, ResolutionError::Unavailable(_)));
}

#[cfg(target_os = "macos")]
#[test]
fn supplied_macos_derivation_uses_home() {
    let environment = supplied(&[("HOME", "/Users/fixture")]);
    let state = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::State,
        Some(&environment),
    )
    .expect("macos supplied state root");
    assert_eq!(
        state.path,
        PathBuf::from(
            "/Users/fixture/Library/Application Support/fixture-app"
        )
    );
    let cache = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::Cache,
        Some(&environment),
    )
    .expect("macos supplied cache root");
    assert_eq!(
        cache.path,
        PathBuf::from("/Users/fixture/Library/Caches/fixture-app")
    );
}

#[cfg(windows)]
#[test]
fn supplied_relative_appdata_is_unavailable() {
    let environment = supplied(&[("APPDATA", r"relative\appdata")]);
    let error = platform_root_with_environment(
        "fixture-app",
        DirectoryClass::Configuration,
        Some(&environment),
    )
    .expect_err("relative supplied APPDATA must not propagate");
    assert!(matches!(error, ResolutionError::Unavailable(_)));
}

#[test]
fn resolver_declared_capture_reads_supplied_environment() {
    let supplied_dir = temp_dir("env-supplied-declared");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty()
                .with("MYAPP_STATE_DIRECTORY", supplied_dir.clone()),
        );
    let root = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect("supplied declared root");
    assert_eq!(root.path, supplied_dir);
    assert_eq!(root.provenance, Provenance::AppvarDirectory);
}

#[cfg(unix)]
#[test]
fn resolver_declared_non_utf8_supplied_value_survives() {
    use std::os::unix::ffi::OsStringExt;
    let bytes = b"/supplied/\xff-state".to_vec();
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(Environment::empty().with(
            "MYAPP_STATE_DIRECTORY",
            std::ffi::OsString::from_vec(bytes.clone()),
        ));
    let root = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect("declared non-UTF8 supplied root");
    assert_eq!(root.path.as_os_str(), std::ffi::OsString::from_vec(bytes));
    assert_eq!(root.provenance, Provenance::AppvarDirectory);
}

#[cfg(target_os = "linux")]
#[test]
fn resolver_snapshot_absence_falls_through_to_supplied_platform() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty().with("HOME", "/home/fixture"),
        );
    let root = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect("supplied platform root");
    assert_eq!(
        root.path,
        PathBuf::from("/home/fixture/.local/state/fixture-app")
    );
    assert_eq!(root.provenance, Provenance::DefaultUserDirectory);
}

#[test]
fn resolver_snapshot_zero_length_is_malformed() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty().with("MYAPP_STATE_DIRECTORY", ""),
        );
    let error = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("zero-length supplied value is malformed");
    assert!(matches!(error, ResolutionError::EmptyPath));
}

#[cfg(target_os = "linux")]
#[test]
fn resolver_exact_case_declared_lookup_in_supplied_mode() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty()
                .with("HOME", "/home/fixture")
                .with("myapp_state_directory", "/supplied/wrong-case"),
        );
    let root = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect("platform fallback on case mismatch");
    assert_eq!(
        root.path,
        PathBuf::from("/home/fixture/.local/state/fixture-app")
    );
    assert_eq!(root.provenance, Provenance::DefaultUserDirectory);
}

#[test]
fn environment_tweaks_compose_and_debug_redacts() {
    let environment = Environment::from_process()
        .with("APPROOTS_TEST_SECRET", "hunter2-secret-value")
        .without("APPROOTS_TEST_SECRET");
    let environment =
        environment.with("APPROOTS_TEST_SECRET", "hunter2-secret-value");
    let rendered = format!("{environment:?}");
    assert!(rendered.contains("APPROOTS_TEST_SECRET"));
    assert!(!rendered.contains("hunter2-secret-value"));
    let removed = environment.without("APPROOTS_TEST_SECRET");
    assert!(!format!("{removed:?}").contains("APPROOTS_TEST_SECRET"));
}

// The from-process independence evidence
// (`from_process_copy_is_independent_of_later_live_changes`)
// lives in the `harness = false` probe test target
// (tests/support/env_probe_main.rs), which both runners
// discover and execute directly: no libtest thread ever
// mutates the environment, and no sibling binary needs
// locating. See that file.

#[test]
fn supplied_environment_never_feeds_discovery_subprocess() {
    const CASE: &str = "supplied-vs-subprocess";
    const TEST: &str = "supplied_environment_never_feeds_discovery_subprocess";
    if is_child(CASE) {
        let repo = PathBuf::from(var("APPROOTS_ENV_REPO"));
        // Hostile live GIT_DIR must still be scrubbed by discovery
        // even though resolution runs under a supplied environment
        // that carries its own (inert) GIT_DIR value.
        let resolver = git_resolver("fixture-app").assign_environment(
            Environment::empty()
                .with("GIT_DIR", "/nonexistent/from-snapshot")
                .with("XDG_STATE_HOME", "/supplied/state"),
        );
        let root = resolver
            .resolve(DirectoryClass::State, None, Some(&repo))
            .expect("discovery unaffected by snapshot GIT_DIR");
        assert_eq!(
            root.path,
            repo.join(".auxiliary").join("state").join("fixture-app")
        );
        assert_eq!(root.provenance, Provenance::Discovery);
        return;
    }
    let repo = git_repo("env-input-repo");
    assert_child_ok(
        spawn_self(
            TEST,
            CASE,
            &[
                ("APPROOTS_ENV_REPO".to_string(), string(repo)),
                (
                    "GIT_DIR".to_string(),
                    string(PathBuf::from("/nonexistent/hostile")),
                ),
            ],
        ),
        "supplied-vs-subprocess",
    );
}

#[test]
fn resolver_supplied_layout_base_composes() {
    let base = temp_dir("env-supplied-base");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_base(DirectoryClass::State, "MYAPP_BASE")
        .assign_environment(
            Environment::empty().with("MYAPP_BASE", base.clone()),
        );
    let root = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect("supplied layout-base root");
    assert_eq!(
        root.path,
        base.join(".auxiliary").join("state").join("fixture-app")
    );
    assert_eq!(root.provenance, Provenance::AppvarBase);
}

#[test]
fn resolver_supplied_declaration_refusals_unchanged() {
    let duplicate = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(Environment::empty());
    let error = duplicate
        .resolve(DirectoryClass::State, None, None)
        .expect_err("duplicate declaration refuses in supplied mode");
    assert!(matches!(
        error,
        ResolutionError::DuplicateEnvDeclaration(DirectoryClass::State)
    ));
    let invalid_name = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "")
        .assign_environment(Environment::empty());
    let error = invalid_name
        .resolve(DirectoryClass::State, None, None)
        .expect_err("invalid declaration name refuses in supplied mode");
    assert!(matches!(
        error,
        ResolutionError::InvalidEnvDeclaration { .. }
    ));
}

#[test]
fn family_gaps_share_one_supplied_value() {
    // Outcome-level sharing proof: both gap kinds resolve the same
    // supplied directory. Exact read-once counting is verified by
    // inspection of the single capture-cache path in `capture_env`
    // (integration tests cannot observe map reads); see tasks 4.3.
    let shared = temp_dir("env-supplied-shared");
    let complete = temp_dir("env-supplied-complete");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_SHARED_DIRECTORY")
        .env_directory(DirectoryClass::Cache, "MYAPP_SHARED_DIRECTORY")
        .assign_environment(
            Environment::empty()
                .with("MYAPP_SHARED_DIRECTORY", shared.clone()),
        );
    let partial = approots::PartialRoots {
        configuration: Some(complete.clone()),
        state: None,
        cache: None,
        data: Some(complete.clone()),
        temporary: Some(complete.clone()),
        execution: Some(complete),
    };
    let bundle = resolver
        .resolve_partially_explicit(&partial, None)
        .expect("family gaps share supplied value");
    assert_eq!(bundle.state.path, shared);
    assert_eq!(bundle.cache.path, shared);
    assert_eq!(bundle.state.provenance, Provenance::AppvarDirectory);
    assert_eq!(bundle.cache.provenance, Provenance::AppvarDirectory);
}

#[cfg(target_os = "linux")]
#[test]
fn supplied_absence_masks_competing_live_overrides() {
    const CASE: &str = "competing-live-overrides";
    const TEST: &str = "supplied_absence_masks_competing_live_overrides";
    if is_child(CASE) {
        // Live process sets both XDG and the declared variable;
        // the supplied environment omits both, so neither may win.
        let resolver = Resolver::new("fixture-app")
            .expect("resolver")
            .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
            .assign_environment(
                Environment::empty().with("HOME", "/home/fixture"),
            );
        let root = resolver
            .resolve(DirectoryClass::State, None, None)
            .expect("supplied platform root");
        assert_eq!(
            root.path,
            PathBuf::from("/home/fixture/.local/state/fixture-app")
        );
        assert_eq!(root.provenance, Provenance::DefaultUserDirectory);
        return;
    }
    assert_child_ok(
        spawn_self(
            TEST,
            CASE,
            &[
                (
                    "XDG_STATE_HOME".to_string(),
                    string(PathBuf::from("/live/xdg-state")),
                ),
                (
                    "MYAPP_STATE_DIRECTORY".to_string(),
                    string(PathBuf::from("/live/declared")),
                ),
            ],
        ),
        "competing live overrides",
    );
}

#[cfg(unix)]
#[test]
fn from_process_without_home_diverges_from_live_passwd_fallback() {
    const CASE: &str = "passwd-fallback-divergence";
    const TEST: &str =
        "from_process_without_home_diverges_from_live_passwd_fallback";
    if is_child(CASE) {
        let supplied = Environment::from_process();
        let supplied_root = approots::platform_root_with_environment(
            "fixture-app",
            DirectoryClass::State,
            Some(&supplied),
        );
        // Supplied mode never consults the passwd database: with
        // HOME unset and no XDG snapshot keys, the user tier is
        // unavailable and the site tier supplies its constant —
        // never the live passwd-derived home path.
        let supplied_root =
            supplied_root.expect("site tier supplies the state root");
        assert_eq!(supplied_root.provenance, Provenance::DefaultSiteDirectory);
        if let Ok(live) =
            approots::platform_root("fixture-app", DirectoryClass::State)
        {
            assert_ne!(
                supplied_root.path, live.path,
                "supplied mode must not reuse the passwd-derived path"
            );
        }
        return;
    }
    let mut vars: Vec<(String, Option<std::ffi::OsString>)> = vec![
        ("HOME".to_string(), None),
        ("XDG_STATE_HOME".to_string(), None),
    ];
    for key in ["XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME"] {
        vars.push((key.to_string(), None));
    }
    assert_child_ok(
        spawn_self(TEST, CASE, &vars),
        "passwd fallback divergence",
    );
}
