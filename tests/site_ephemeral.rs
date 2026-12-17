//! Ephemeral classes (`Temporary`/`Execution`), the site tier,
//! and their chain/family integration. Live-environment cases
//! run in spawned children with fixture-owned environments
//! (never mutating the runner's process environment); supplied
//! cases are pure over an assigned `Environment`.

mod common;

use std::path::PathBuf;

use approots::{
    AbsenceAction, DirectoryClass, EntrySource, Environment, LocalStructure,
    PartialRoots, Provenance, ResolutionError, ResolverEntry,
};

use common::*;

/// Live `Execution` derivation on Linux: absolute
/// `XDG_RUNTIME_DIR` supplies the per-user runtime root;
/// relative reads unavailable (no site form, no cwd).
#[cfg(target_os = "linux")]
#[test]
fn live_execution_runtime_dir() {
    const CASE: &str = "live-execution";
    const TEST: &str = "live_execution_runtime_dir";
    if is_child(CASE) {
        let root =
            approots::platform_root("fixture-app", DirectoryClass::Execution);
        match var("APPROOTS_EXEC_MODE").as_str() {
            "absolute" => {
                let root = root.expect("runtime root");
                assert_eq!(
                    root.path,
                    PathBuf::from("/run/fixture-user").join("fixture-app")
                );
                assert_eq!(root.provenance, Provenance::SysvarUserDirectory);
            },
            "relative" => {
                assert!(
                    matches!(root, Err(ResolutionError::Unavailable(_))),
                    "relative runtime dir must be unavailable, got {root:?}"
                );
            },
            other => panic!("unknown mode {other}"),
        }
        return;
    }
    let home = fixture_home();
    for (label, mode, runtime) in [
        ("absolute", "absolute", Some("/run/fixture-user")),
        ("relative", "relative", Some("relative/runtime")),
        ("unset", "relative", None),
    ] {
        let mut vars = vec![
            (
                "APPROOTS_EXEC_MODE".to_string(),
                Some(mode.to_string().into()),
            ),
            (
                "XDG_RUNTIME_DIR".to_string(),
                runtime.map(std::ffi::OsString::from),
            ),
        ];
        hermetic(&mut vars, &home);
        assert_child_ok(
            spawn_self(TEST, CASE, &vars),
            &format!("live execution {label}"),
        );
    }
}

/// Live `Temporary` on Linux: `TMPDIR` is the site sysvar;
/// without it the `/tmp` constant supplies the site tier.
#[cfg(target_os = "linux")]
#[test]
fn live_temporary_site_tier() {
    const CASE: &str = "live-temporary";
    const TEST: &str = "live_temporary_site_tier";
    if is_child(CASE) {
        let root =
            approots::platform_root("fixture-app", DirectoryClass::Temporary)
                .expect("temporary root");
        match var("APPROOTS_EXEC_MODE").as_str() {
            "tmpdir" => {
                assert_eq!(root.path, PathBuf::from("/alt/tmp/fixture-app"));
                assert_eq!(root.provenance, Provenance::SysvarSiteDirectory);
            },
            "unset" => {
                assert_eq!(root.path, PathBuf::from("/tmp/fixture-app"));
                assert_eq!(root.provenance, Provenance::DefaultSiteDirectory);
            },
            other => panic!("unknown mode {other}"),
        }
        return;
    }
    let home = fixture_home();
    for (label, mode, tmpdir) in [
        ("tmpdir", "tmpdir", Some("/alt/tmp")),
        ("unset", "unset", None),
    ] {
        let mut vars = vec![
            (
                "APPROOTS_EXEC_MODE".to_string(),
                Some(mode.to_string().into()),
            ),
            ("TMPDIR".to_string(), tmpdir.map(std::ffi::OsString::from)),
        ];
        hermetic(&mut vars, &home);
        assert_child_ok(
            spawn_self(TEST, CASE, &vars),
            &format!("live temporary {label}"),
        );
    }
}

/// Windows live ephemeral tiers: `TEMP` supplies `Temporary`
/// at the user tier; `Execution` has no platform form.
#[cfg(windows)]
#[test]
fn live_windows_temporary_and_execution() {
    const CASE: &str = "live-windows-eph";
    const TEST: &str = "live_windows_temporary_and_execution";
    if is_child(CASE) {
        let temp_root =
            approots::platform_root("fixture-app", DirectoryClass::Temporary)
                .expect("windows temporary");
        let expected = match var("APPROOTS_TEMP_MODE").as_str() {
            "temp" => r"C:\AltTemp\fixture-app",
            // Relative TEMP must not shadow absolute TMP.
            "tmp-fallback" => r"C:\AltTmp\fixture-app",
            other => panic!("unknown mode {other}"),
        };
        assert_eq!(temp_root.path, PathBuf::from(expected));
        assert_eq!(temp_root.provenance, Provenance::SysvarUserDirectory);
        assert!(matches!(
            approots::platform_root("fixture-app", DirectoryClass::Execution),
            Err(ResolutionError::Unavailable(_))
        ));
        return;
    }
    assert_child_ok(
        spawn_self(
            TEST,
            CASE,
            &[
                ("APPROOTS_TEMP_MODE".to_string(), Some("temp".into())),
                ("TEMP".to_string(), Some(r"C:\AltTemp".into())),
                ("TMP".to_string(), None),
            ],
        ),
        "windows ephemeral live TEMP",
    );
    assert_child_ok(
        spawn_self(
            TEST,
            CASE,
            &[
                (
                    "APPROOTS_TEMP_MODE".to_string(),
                    Some("tmp-fallback".into()),
                ),
                ("TEMP".to_string(), Some(r"relative\temp".into())),
                ("TMP".to_string(), Some(r"C:\AltTmp".into())),
            ],
        ),
        "windows ephemeral live relative TEMP",
    );
}

/// macOS live ephemeral tiers: per-user `TMPDIR` supplies both
/// ephemeral classes at the user tier.
#[cfg(target_os = "macos")]
#[test]
fn live_macos_ephemeral_tmpdir() {
    const CASE: &str = "live-macos-eph";
    const TEST: &str = "live_macos_ephemeral_tmpdir";
    if is_child(CASE) {
        for class in [DirectoryClass::Execution, DirectoryClass::Temporary] {
            let root = approots::platform_root("fixture-app", class)
                .unwrap_or_else(|_| panic!("{class:?} from TMPDIR"));
            assert_eq!(
                root.path,
                PathBuf::from("/tmp/fixture-user/fixture-app"),
                "{class:?}"
            );
            assert_eq!(root.provenance, Provenance::SysvarUserDirectory);
        }
        return;
    }
    assert_child_ok(
        spawn_self(
            TEST,
            CASE,
            &[("TMPDIR".to_string(), Some("/tmp/fixture-user".into()))],
        ),
        "macos ephemeral live",
    );
}

/// Supplied site derivation: XDG system lists take the first
/// valid absolute entry (empty/relative skipped, never cwd);
/// absent lists fall to platform constants. Windows rows are
/// input-derived only (no constants).
#[test]
fn supplied_site_derivation_matrix() {
    // (class, snapshot key, snapshot value, expected site base).
    // Fixture input and expected base are separate values: a
    // Windows drive colon is never a list marker.
    let cases: Vec<(DirectoryClass, &str, &str, PathBuf)> =
        if cfg!(target_os = "linux") {
            vec![
                (
                    DirectoryClass::Configuration,
                    "XDG_CONFIG_DIRS",
                    "/opt/company:/etc/xdg",
                    PathBuf::from("/opt/company"),
                ),
                (
                    DirectoryClass::Data,
                    "XDG_DATA_DIRS",
                    ":relative:/usr/share:",
                    PathBuf::from("/usr/share"),
                ),
                (
                    DirectoryClass::Temporary,
                    "TMPDIR",
                    "/alt/tmp",
                    PathBuf::from("/alt/tmp"),
                ),
            ]
        } else if cfg!(windows) {
            vec![
                (
                    DirectoryClass::Configuration,
                    "ProgramData",
                    r"C:\ProgramData",
                    PathBuf::from(r"C:\ProgramData"),
                ),
                (
                    DirectoryClass::Temporary,
                    "SystemRoot",
                    r"C:\Windows",
                    PathBuf::from(r"C:\Windows\Temp"),
                ),
            ]
        } else {
            vec![]
        };
    for (class, key, value, expected_base) in cases {
        let environment = Environment::empty().with(key, value);
        let root = approots::platform_root_with_environment(
            "fixture-app",
            class,
            Some(&environment),
        )
        .unwrap_or_else(|_| panic!("{class:?} supplied site root"));
        // User tier derives nothing from these keys alone
        // (HOME/APPDATA absent), so the site tier decides.
        assert_eq!(root.path, expected_base.join("fixture-app"), "{class:?}");
        assert_eq!(
            root.provenance,
            Provenance::SysvarSiteDirectory,
            "{class:?}"
        );
    }
    // Windows Temporary via SystemRoot is variable-derived:
    // never DefaultSiteDirectory (also covered above), and a
    // relative SystemRoot leaves the site tier absent.
    if cfg!(windows) {
        let environment =
            Environment::empty().with("SystemRoot", r"relative\root");
        assert!(matches!(
            approots::platform_root_with_environment(
                "fixture-app",
                DirectoryClass::Temporary,
                Some(&environment),
            ),
            Err(ResolutionError::Unavailable(_))
        ));
    }
    // Linux list with no valid entry falls to the constant.
    if cfg!(target_os = "linux") {
        let environment =
            Environment::empty().with("XDG_CONFIG_DIRS", "relative::");
        let root = approots::platform_root_with_environment(
            "fixture-app",
            DirectoryClass::Configuration,
            Some(&environment),
        )
        .expect("constant fallback");
        assert_eq!(root.path, PathBuf::from("/etc/xdg/fixture-app"));
        assert_eq!(root.provenance, Provenance::DefaultSiteDirectory);
    }
}

/// Supplied ephemeral user tiers: runtime/temp keys derive at
/// the user tier where the platform defines one.
#[test]
fn supplied_ephemeral_user_tiers() {
    if cfg!(target_os = "linux") {
        let environment =
            Environment::empty().with("XDG_RUNTIME_DIR", "/run/fixture-user");
        let root = approots::platform_root_with_environment(
            "fixture-app",
            DirectoryClass::Execution,
            Some(&environment),
        )
        .expect("supplied execution");
        assert_eq!(root.path, PathBuf::from("/run/fixture-user/fixture-app"));
        assert_eq!(root.provenance, Provenance::SysvarUserDirectory);
        // Relative runtime key: unavailable (no site form).
        let environment = Environment::empty().with("XDG_RUNTIME_DIR", "rel");
        assert!(matches!(
            approots::platform_root_with_environment(
                "fixture-app",
                DirectoryClass::Execution,
                Some(&environment),
            ),
            Err(ResolutionError::Unavailable(_))
        ));
    }
    if cfg!(target_os = "macos") {
        let environment =
            Environment::empty().with("TMPDIR", "/tmp/fixture-user");
        for class in [DirectoryClass::Execution, DirectoryClass::Temporary] {
            let root = approots::platform_root_with_environment(
                "fixture-app",
                class,
                Some(&environment),
            )
            .unwrap_or_else(|_| panic!("{class:?} supplied"));
            assert_eq!(
                root.path,
                PathBuf::from("/tmp/fixture-user/fixture-app"),
                "{class:?}"
            );
            assert_eq!(root.provenance, Provenance::SysvarUserDirectory);
        }
    }
    if cfg!(windows) {
        let environment = Environment::empty().with("TEMP", r"C:\AltTemp");
        let root = approots::platform_root_with_environment(
            "fixture-app",
            DirectoryClass::Temporary,
            Some(&environment),
        )
        .expect("supplied windows temporary");
        assert_eq!(root.path, PathBuf::from(r"C:\AltTemp\fixture-app"));
        assert_eq!(root.provenance, Provenance::SysvarUserDirectory);
        assert!(matches!(
            approots::platform_root_with_environment(
                "fixture-app",
                DirectoryClass::Execution,
                Some(&environment),
            ),
            Err(ResolutionError::Unavailable(_))
        ));
        // First ABSOLUTE wins: a relative TEMP must not shadow
        // an absolute TMP.
        let environment = Environment::empty()
            .with("TEMP", r"relative\temp")
            .with("TMP", r"C:\AltTmp");
        let root = approots::platform_root_with_environment(
            "fixture-app",
            DirectoryClass::Temporary,
            Some(&environment),
        )
        .expect("absolute TMP wins over relative TEMP");
        assert_eq!(root.path, PathBuf::from(r"C:\AltTmp\fixture-app"));
        assert_eq!(root.provenance, Provenance::SysvarUserDirectory);
    }
}

fn supplied_resolver(environment: Environment) -> approots::Resolver {
    approots::Resolver::new("fixture-app")
        .expect("resolver")
        .assign_environment(environment)
}

/// Default chain reaches the site tier for `Temporary` when the
/// user tier derives nothing (Linux supplied-empty).
#[test]
fn chain_default_reaches_site_for_temporary() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let root = supplied_resolver(Environment::empty())
        .resolve(DirectoryClass::Temporary, None, None)
        .expect("site temporary");
    assert_eq!(root.path, PathBuf::from("/tmp/fixture-app"));
    assert_eq!(root.provenance, Provenance::DefaultSiteDirectory);
}

/// Omitting the site entry removes site fallback entirely.
#[test]
fn chain_without_site_entry_reaches_terminus() {
    let resolver = approots::Resolver::new("fixture-app")
        .expect("resolver")
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![ResolverEntry::new(
            EntrySource::UserDirectory,
        )]);
    let error = resolver
        .resolve(DirectoryClass::Temporary, None, None)
        .expect_err("no site entry, no site fallback");
    assert!(matches!(error, ResolutionError::Unavailable(_)));
}

/// A `Fail`-tagged site entry names `SiteDirectory` when the
/// class has no site form.
#[test]
fn chain_fail_on_absent_site_entry() {
    let resolver = approots::Resolver::new("fixture-app")
        .expect("resolver")
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![ResolverEntry::with_absence(
            EntrySource::SiteDirectory,
            AbsenceAction::Fail,
        )]);
    let error = resolver
        .resolve(DirectoryClass::Execution, None, None)
        .expect_err("execution has no site form");
    assert!(matches!(
        error,
        ResolutionError::MissingEntry {
            source: EntrySource::SiteDirectory
        }
    ));
}

/// Site production is an argument-validation trigger, proven
/// with a Discovery-free assigned chain (the default chain's
/// earlier discovery validation would mask a missing trigger).
#[test]
fn chain_site_production_validates_arguments() {
    let resolver = approots::Resolver::new("fixture-app")
        .expect("resolver")
        .register_devfile(approots::DevfileDiscovererCargo)
        .expect("register devfile")
        .discoverer_argument(
            approots::DiscovererGenus::Devfile,
            "bogus-key",
            "bogus-value",
        )
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![ResolverEntry::new(
            EntrySource::SiteDirectory,
        )]);
    // Linux/macOS site tier produces a root for Configuration;
    // on Windows the site row needs ProgramData in the snapshot.
    let resolver = if cfg!(windows) {
        resolver.assign_environment(
            Environment::empty().with("ProgramData", r"C:\ProgramData"),
        )
    } else {
        resolver
    };
    let error = resolver
        .resolve(DirectoryClass::Configuration, None, None)
        .expect_err("site production validates arguments");
    assert!(matches!(
        error,
        ResolutionError::InvalidDiscovererArgument { .. }
    ));
}

/// Family: six-kind bundle fills ephemeral gaps through the
/// chain; an unfillable Execution gap fails the bundle
/// atomically until supplied.
#[test]
fn family_six_kind_and_execution_atomicity() {
    // Witness inputs make every non-Execution gap viable on
    // every platform (Windows site/user keys included), so the
    // refusal isolates the Execution gap instead of tripping an
    // earlier Configuration gap.
    let witness_env = || {
        let mut environment = Environment::empty();
        if cfg!(windows) {
            environment = environment
                .with("ProgramData", r"C:\ProgramData")
                .with("SystemRoot", r"C:\Windows")
                .with("TEMP", r"C:\FixtureTemp");
        }
        environment
    };
    // Recovery shape on every platform: Execution supplied
    // literally, remaining gaps fill (supplied environment).
    let execution = if cfg!(windows) {
        PathBuf::from(r"C:\fixture\execution")
    } else {
        PathBuf::from("/fixture/execution")
    };
    let partial = PartialRoots {
        execution: Some(execution.clone()),
        ..Default::default()
    };
    let bundle = supplied_resolver(witness_env())
        .resolve_partially_explicit(&partial, None)
        .expect("six-kind bundle");
    assert_eq!(bundle.execution.path, execution);
    assert_eq!(bundle.execution.provenance, Provenance::ExplicitDirectory);
    if cfg!(target_os = "linux") {
        assert_eq!(
            bundle.temporary.provenance,
            Provenance::DefaultSiteDirectory
        );
        assert_eq!(
            bundle.configuration.provenance,
            Provenance::DefaultSiteDirectory
        );
    }

    // Refusal shape: supplied environment without the runtime
    // key (Linux/macOS) or any key (Windows) — the Execution gap
    // cannot fill and the bundle fails atomically naming it.
    let error = supplied_resolver(witness_env())
        .resolve_partially_explicit(&PartialRoots::default(), None)
        .expect_err("execution gap fails the bundle");
    assert!(matches!(
        error,
        ResolutionError::Unavailable(DirectoryClass::Execution)
    ));
}

/// Local composition covers the ephemeral classes with default
/// and overridden segments; platform tiers never apply it.
#[test]
fn local_composition_ephemeral_classes() {
    let base = approots::ResolvedRoot {
        path: if cfg!(windows) {
            PathBuf::from(r"C:\fixture\base")
        } else {
            PathBuf::from("/fixture/base")
        },
        provenance: Provenance::ExplicitBase,
    };
    let structure = LocalStructure::default();
    for (class, segment) in [
        (DirectoryClass::Temporary, "temporary"),
        (DirectoryClass::Execution, "execution"),
    ] {
        let root =
            approots::local_root(&base, class, "fixture-app", &structure)
                .unwrap_or_else(|_| panic!("{class:?} composition"));
        assert!(
            root.path
                .ends_with(PathBuf::from(segment).join("fixture-app")),
            "{class:?}: {}",
            root.path.display()
        );
        assert_eq!(root.provenance, Provenance::ExplicitBase);
    }
    let overridden = LocalStructure {
        execution: PathBuf::from("run"),
        ..Default::default()
    };
    let root = approots::local_root(
        &base,
        DirectoryClass::Execution,
        "fixture-app",
        &overridden,
    )
    .expect("overridden segment");
    assert!(root.path.ends_with(PathBuf::from("run/fixture-app")));
    // Escape-shaped override refuses for ephemeral classes too.
    let escaping = LocalStructure {
        temporary: PathBuf::from("../escape"),
        ..Default::default()
    };
    assert!(matches!(
        approots::local_root(
            &base,
            DirectoryClass::Temporary,
            "fixture-app",
            &escaping,
        ),
        Err(ResolutionError::InvalidName(_))
    ));
}
