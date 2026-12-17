//! Family (`resolve_partially_explicit`) resolution tests,
//! extracted from discovery.rs for file-size limits.

mod common;

use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use approots::{
    DevfileDiscovererCargo, DirectoryClass, DiscovererGenus, LocalStructure,
    PartialRoots, Provenance, ResolutionError, Resolver, local_root,
};
use common::*;

/// Builds an all-filled family from six distinct absolute bases.
fn filled_family(tag: &str) -> (PartialRoots, Vec<PathBuf>) {
    let mut paths = Vec::new();
    let mut pick = |kind: &str| {
        let base = temp_dir(&format!("{tag}-{kind}"));
        paths.push(base.clone());
        Some(base)
    };
    let partial = PartialRoots {
        configuration: pick("configuration"),
        state: pick("state"),
        cache: pick("cache"),
        data: pick("data"),
        temporary: pick("temporary"),
        execution: pick("execution"),
    };
    (partial, paths)
}

#[test]
fn family_all_filled_validates_without_executing() {
    // StrictVcs requires `mode = strict` but gets no bag, and the
    // devfile bag is invalid: all-filled bypasses argument
    // validation, discovery, and platform entirely, so nothing
    // executes and every root reports ExplicitDirectory.
    let validations = Arc::new(AtomicUsize::new(0));
    let executions = Arc::new(AtomicUsize::new(0));
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(StrictVcs {
            validations: Arc::clone(&validations),
            executions: Arc::clone(&executions),
        })
        .expect("register vcs")
        .register_devfile(DevfileDiscovererCargo)
        .expect("register devfile")
        .discoverer_argument(DiscovererGenus::Devfile, "bogus", "1");
    let (partial, paths) = filled_family("family-valid");
    let base = temp_dir("family-start");
    let bundle = resolver
        .resolve_partially_explicit(&partial, Some(&base))
        .expect("all filled");
    for (root, path) in [
        (&bundle.configuration, &paths[0]),
        (&bundle.state, &paths[1]),
        (&bundle.cache, &paths[2]),
        (&bundle.data, &paths[3]),
        (&bundle.temporary, &paths[4]),
        (&bundle.execution, &paths[5]),
    ] {
        assert_eq!(&root.path, path);
        assert_eq!(root.provenance, Provenance::ExplicitDirectory);
    }
    assert_eq!(validations.load(Ordering::SeqCst), 0);
    assert_eq!(executions.load(Ordering::SeqCst), 0);
}

#[test]
fn family_gaps_fill_through_discovery() {
    // Only State supplied; the rest run the normal chain. With the
    // Cargo discoverer and a fixture start, gaps resolve through the
    // standalone upward search as Discovery.
    let outer = temp_dir("family-gaps");
    fs::write(
        outer.join("Cargo.toml"),
        "[package]\nname = \"fixture-app\"\nversion = \"0.1.0\"\n",
    )
    .expect("outer manifest");
    let leaf = outer.join("nested");
    fs::create_dir_all(&leaf).expect("leaf dir");
    let state = temp_dir("family-state");
    let partial = PartialRoots {
        configuration: None,
        state: Some(state.clone()),
        cache: None,
        data: None,
        temporary: None,
        execution: None,
    };
    let bundle = cargo_resolver("fixture-app")
        .resolve_partially_explicit(&partial, Some(&leaf))
        .expect("gaps fill");
    assert_eq!(bundle.state.path, state);
    assert_eq!(bundle.state.provenance, Provenance::ExplicitDirectory);
    for (root, segment) in [
        (&bundle.configuration, "configuration"),
        (&bundle.cache, "cache"),
        (&bundle.data, "data"),
    ] {
        assert_eq!(
            root.path,
            outer.join(".auxiliary").join(segment).join("fixture-app"),
            "gap resolves through discovery"
        );
        assert_eq!(root.provenance, Provenance::Discovery);
    }
}

#[test]
fn family_gaps_without_start_fall_back_to_platform() {
    // No start and no discoverers: gaps fall back to platform roots
    // without consulting ambient state; a bad argument bag still
    // errors instead of falling through silently.
    let state = temp_dir("family-nostart");
    let partial = PartialRoots {
        configuration: None,
        state: Some(state.clone()),
        cache: None,
        data: None,
        temporary: None,
        execution: Some(state.clone()),
    };
    let bundle = Resolver::new("fixture-app")
        .expect("resolver")
        .resolve_partially_explicit(&partial, None)
        .expect("platform fallback");
    assert_eq!(bundle.state.path, state);
    for root in [&bundle.configuration, &bundle.cache, &bundle.data] {
        assert!(matches!(
            root.provenance,
            Provenance::SysvarUserDirectory | Provenance::DefaultUserDirectory
        ));
    }
    // A bad bag is not suppressed by the platform fallback.
    let outcome = Resolver::new("fixture-app")
        .expect("resolver")
        .register_devfile(DevfileDiscovererCargo)
        .expect("register devfile")
        .discoverer_argument(DiscovererGenus::Devfile, "bogus", "1")
        .resolve_partially_explicit(&partial, None);
    assert!(matches!(
        outcome,
        Err(ResolutionError::InvalidDiscovererArgument { .. })
    ));
}

#[test]
fn family_registered_discoverer_never_runs_without_start() {
    // A valid registered discoverer with all gaps and no start:
    // discovery must not execute (zero counter) and every kind
    // reports platform provenance. Catches an ambient-origin mutant
    // that falls back to the process working directory.
    let validations = Arc::new(AtomicUsize::new(0));
    let executions = Arc::new(AtomicUsize::new(0));
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(StrictVcs {
            validations: Arc::clone(&validations),
            executions: Arc::clone(&executions),
        })
        .expect("register vcs")
        .discoverer_argument(DiscovererGenus::Vcs, "mode", "strict");
    let bundle = resolver
        .resolve_partially_explicit(
            &PartialRoots {
                execution: Some(temp_dir("family-nostart-exec")),
                ..Default::default()
            },
            None,
        )
        .expect("platform fallback");
    assert_eq!(
        executions.load(Ordering::SeqCst),
        0,
        "discovery executed without a start directory"
    );
    assert!(
        validations.load(Ordering::SeqCst) > 0,
        "argument validation ran and passed"
    );
    for root in [
        &bundle.configuration,
        &bundle.state,
        &bundle.cache,
        &bundle.data,
    ] {
        assert!(matches!(
            root.provenance,
            Provenance::SysvarUserDirectory | Provenance::DefaultUserDirectory
        ));
    }
}

#[test]
fn family_invalid_some_fails_before_gap_filling() {
    // Configuration is an early gap while State is an invalid late
    // `Some`: the typed refusal surfaces before any gap work runs —
    // no argument validation, no discovery, no executions.
    let validations = Arc::new(AtomicUsize::new(0));
    let executions = Arc::new(AtomicUsize::new(0));
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(StrictVcs {
            validations: Arc::clone(&validations),
            executions: Arc::clone(&executions),
        })
        .expect("register vcs")
        .register_devfile(DevfileDiscovererCargo)
        .expect("register devfile");
    let base = temp_dir("family-order");
    let partial = PartialRoots {
        configuration: None,
        state: Some(PathBuf::new()),
        cache: None,
        data: None,
        temporary: None,
        execution: None,
    };
    assert!(matches!(
        resolver.resolve_partially_explicit(&partial, Some(&base)),
        Err(ResolutionError::EmptyPath)
    ));
    assert_eq!(validations.load(Ordering::SeqCst), 0);
    assert_eq!(executions.load(Ordering::SeqCst), 0);
}

#[test]
fn family_some_roots_are_used_literally() {
    // Base-shaped values are used exactly as given: no class or
    // structure segments are appended to a `Some` value.
    let raw_base = temp_dir("family-literal").join("litrpg");
    let partial = PartialRoots {
        configuration: Some(raw_base.clone()),
        state: Some(raw_base.clone()),
        cache: Some(raw_base.clone()),
        data: Some(raw_base.clone()),
        temporary: Some(raw_base.clone()),
        execution: Some(raw_base.clone()),
    };
    let bundle = Resolver::new("litrpg")
        .expect("resolver")
        .resolve_partially_explicit(&partial, None)
        .expect("literal bundle");
    for root in [
        &bundle.configuration,
        &bundle.state,
        &bundle.cache,
        &bundle.data,
    ] {
        assert_eq!(root.path, raw_base);
        assert_eq!(root.provenance, Provenance::ExplicitDirectory);
    }
}

#[test]
fn local_root_composes_exactly_and_inherits_provenance() {
    let structure = LocalStructure::default();
    // Supplied base example from the contract. The base is never
    // created: composition is pure and platform-portable.
    let supplied_base = temp_dir("supplied-base");
    let supplied = local_root(
        &approots::ResolvedRoot {
            path: supplied_base.clone(),
            provenance: Provenance::ExplicitBase,
        },
        DirectoryClass::State,
        "litrpg",
        &structure,
    )
    .expect("supplied base");
    assert_eq!(supplied.path, supplied_base.join(".auxiliary/state/litrpg"));
    assert_eq!(supplied.provenance, Provenance::ExplicitBase);
    // A raw base ending in the application name still composes
    // literally: rawness is a caller precondition, not a checked shape.
    let raw_base = temp_dir("raw-base").join("litrpg");
    let raw = local_root(
        &approots::ResolvedRoot {
            path: raw_base.clone(),
            provenance: Provenance::ExplicitDirectory,
        },
        DirectoryClass::State,
        "litrpg",
        &structure,
    )
    .expect("raw base");
    assert_eq!(raw.path, raw_base.join(".auxiliary/state/litrpg"));
    assert_eq!(raw.provenance, Provenance::ExplicitDirectory);
}

#[test]
fn local_root_refuses_unresolved_bases() {
    let structure = LocalStructure::default();
    let base = |path: PathBuf, provenance: Provenance| {
        approots::ResolvedRoot { path, provenance }
    };
    // Empty and relative bases are typed refusals, never propagated
    // relative roots: local_root takes no explicit start directory.
    assert!(matches!(
        local_root(
            &base(PathBuf::new(), Provenance::ExplicitBase),
            DirectoryClass::State,
            "fixture-app",
            &structure,
        ),
        Err(ResolutionError::EmptyPath)
    ));
    assert!(matches!(
        local_root(
            &base(PathBuf::from("relative/base"), Provenance::ExplicitBase,),
            DirectoryClass::State,
            "fixture-app",
            &structure,
        ),
        Err(ResolutionError::RelativeStartDirectory(_))
    ));
    #[cfg(windows)]
    {
        // Windows shapes consult ambient drive state or replace the
        // base during a join.
        assert!(matches!(
            local_root(
                &base(PathBuf::from("C:foo"), Provenance::ExplicitBase,),
                DirectoryClass::State,
                "fixture-app",
                &structure,
            ),
            Err(ResolutionError::InvalidName(_))
        ));
        assert!(matches!(
            local_root(
                &base(PathBuf::from("\\foo"), Provenance::ExplicitBase,),
                DirectoryClass::State,
                "fixture-app",
                &structure,
            ),
            Err(ResolutionError::InvalidName(_))
        ));
    }
}

#[test]
fn platform_tier_never_applies_local_structure() {
    // With no discoverers, a non-repository start resolves the
    // platform root exactly once namespaced: no `.auxiliary` segment
    // is ever applied on the platform tier.
    let plain = temp_dir("platform-tier");
    for class in [
        DirectoryClass::Configuration,
        DirectoryClass::State,
        DirectoryClass::Cache,
        DirectoryClass::Data,
    ] {
        let resolved = Resolver::new("fixture-app")
            .expect("resolver")
            .resolve(class, None, Some(&plain))
            .expect("platform tier");
        assert_eq!(
            resolved.path.file_name().expect("file name"),
            "fixture-app"
        );
        assert!(
            !resolved
                .path
                .components()
                .any(|component| component.as_os_str() == ".auxiliary")
        );
    }
}

#[test]
fn discovery_ignores_process_working_directory() {
    // Child mode: resolve a fixed start under a foreign cwd.
    if let Ok(start) = std::env::var("APPROOTS_CWD_CHILD") {
        let start = PathBuf::from(&start);
        let expected =
            PathBuf::from(std::env::var("APPROOTS_CWD_EXPECT").expect("base"));
        let resolved = git_resolver("fixture-app")
            .resolve(DirectoryClass::State, None, Some(&start))
            .expect("child resolve");
        assert_eq!(
            resolved.path,
            expected.join(".auxiliary/state/fixture-app")
        );
        return;
    }
    let repo = git_repo("cwd-proof");
    let exe = std::env::current_exe().expect("test exe");
    for cwd in [temp_dir("cwd-a"), temp_dir("cwd-b")] {
        let output = Command::new(&exe)
            .args([
                "discovery_ignores_process_working_directory",
                "--exact",
                "--nocapture",
            ])
            .env("APPROOTS_CWD_CHILD", &repo)
            .env("APPROOTS_CWD_EXPECT", &repo)
            .current_dir(&cwd)
            .output()
            .expect("spawn cwd child");
        assert!(
            output.status.success(),
            "cwd child failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
