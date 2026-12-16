//! Configurable resolution chains: entry order, absence
//! actions, implicit terminus, capture eligibility, and
//! reach-ordered validation. Supplied environments keep these
//! tests hermetic; live-environment cases use child processes.

mod common;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use approots::{
    AbsenceAction, DirectoryClass, DiscoveredBase, Discoverer,
    DiscovererGenus, EntrySource, Environment, PartialRoots, Provenance,
    ResolutionError, ResolvedRoot, Resolver, ResolverEntry, Terminus,
    VcsDiscoverer,
};
use common::*;

fn entry(source: EntrySource) -> ResolverEntry {
    ResolverEntry::new(source)
}

fn failing(source: EntrySource) -> ResolverEntry {
    ResolverEntry::with_absence(source, AbsenceAction::Fail)
}

#[cfg(not(windows))]
fn home_env() -> Environment {
    Environment::empty().with("HOME", "/home/fixture")
}

#[cfg(target_os = "linux")]
#[test]
fn reversed_order_prefers_platform_when_both_viable() {
    let repo = git_repo("chain-reversed");
    let resolver = git_resolver("fixture-app")
        .assign_environment(home_env())
        .assign_resolver_entries(vec![
            entry(EntrySource::UserDirectory),
            entry(EntrySource::Discovery),
        ]);
    let root = resolver
        .resolve(DirectoryClass::State, None, Some(&repo))
        .expect("platform wins under reversed order");
    assert_eq!(
        root.path,
        PathBuf::from("/home/fixture/.local/state/fixture-app")
    );
    assert_eq!(root.provenance, Provenance::DefaultUserDirectory);
}

#[cfg(not(windows))]
#[test]
fn omitted_explicit_entry_ignores_argument() {
    let explicit = temp_dir("chain-ignored-explicit");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .assign_environment(home_env())
        .assign_resolver_entries(vec![entry(EntrySource::UserDirectory)]);
    let root = resolver
        .resolve(DirectoryClass::State, Some(&explicit), None)
        .expect("platform root; explicit entry omitted");
    assert_ne!(root.path, explicit);
}

#[test]
fn fail_on_absent_explicit_names_source() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .assign_resolver_entries(vec![failing(
            EntrySource::ExplicitDirectory,
        )]);
    let error = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("absent explicit under Fail");
    assert!(matches!(
        error,
        ResolutionError::MissingEntry {
            source: EntrySource::ExplicitDirectory
        }
    ));
}

#[test]
fn fail_on_absent_discovery_outside_repo() {
    let start = temp_dir("chain-no-repo");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(approots::VcsDiscovererGit)
        .expect("register vcs")
        .assign_resolver_entries(vec![failing(EntrySource::Discovery)]);
    let error = resolver
        .resolve(DirectoryClass::State, None, Some(&start))
        .expect_err("absent discovery under Fail");
    assert!(matches!(
        error,
        ResolutionError::MissingEntry {
            source: EntrySource::Discovery
        }
    ));
}

#[test]
fn fail_on_absent_appvar_and_unavailable_platform() {
    let env_resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![
            failing(EntrySource::AppvarDirectory),
            entry(EntrySource::UserDirectory),
        ]);
    let error = env_resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("absent appvar under Fail");
    assert!(matches!(
        error,
        ResolutionError::MissingEntry {
            source: EntrySource::AppvarDirectory
        }
    ));

    let platform_resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![failing(EntrySource::UserDirectory)]);
    let error = platform_resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("unavailable platform under Fail");
    assert!(matches!(
        error,
        ResolutionError::MissingEntry {
            source: EntrySource::UserDirectory
        }
    ));
}

#[test]
fn reached_invalid_env_errors_under_continue() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty()
                .with("HOME", "/home/fixture")
                .with("MYAPP_STATE_DIRECTORY", ""),
        )
        .assign_resolver_entries(vec![
            entry(EntrySource::AppvarDirectory),
            entry(EntrySource::UserDirectory),
        ]);
    let error = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("reached malformed env under Continue");
    assert!(matches!(error, ResolutionError::EmptyPath));
}

#[test]
fn reached_invalid_env_errors_under_fail() {
    // AbsenceAction::Fail governs ABSENCE of a reachable entry;
    // a reached malformed value is a typed error under either
    // action, never a MissingEntry.
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty()
                .with("HOME", "/home/fixture")
                .with("MYAPP_STATE_DIRECTORY", ""),
        )
        .assign_resolver_entries(vec![
            failing(EntrySource::AppvarDirectory),
            entry(EntrySource::UserDirectory),
        ]);
    let error = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("reached malformed env under Fail");
    assert!(matches!(error, ResolutionError::EmptyPath));
}

#[test]
fn earlier_discovery_failure_preempts_later_malformed_env() {
    // Reach order: the earlier Discovery entry fails (absent
    // under Fail) before the later declared-env entry is ever
    // evaluated, so the malformed env value cannot surface.
    let start = temp_dir("chain-early-fail");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(approots::VcsDiscovererGit)
        .expect("register vcs")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty()
                .with("HOME", "/home/fixture")
                .with("MYAPP_STATE_DIRECTORY", ""),
        )
        .assign_resolver_entries(vec![
            failing(EntrySource::Discovery),
            entry(EntrySource::AppvarDirectory),
        ]);
    let error = resolver
        .resolve(DirectoryClass::State, None, Some(&start))
        .expect_err("earlier discovery failure wins");
    assert!(matches!(
        error,
        ResolutionError::MissingEntry {
            source: EntrySource::Discovery
        }
    ));
}

#[test]
fn terminus_present_supplies_root_after_continuation() {
    let fallback = temp_dir("chain-terminus");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![entry(EntrySource::UserDirectory)])
        .assign_terminus(Terminus::Present(ResolvedRoot {
            path: fallback.clone(),
            provenance: Provenance::ExplicitDirectory,
        }));
    let root = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect("terminus root");
    assert_eq!(root.path, fallback);
    assert_eq!(root.provenance, Provenance::ExplicitDirectory);
}

#[test]
fn terminus_absent_preserves_unavailable() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![entry(EntrySource::UserDirectory)]);
    let error = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("absent terminus keeps terminal error");
    assert!(matches!(error, ResolutionError::Unavailable(_)));
}

#[test]
fn terminus_present_invalid_root_is_refused_at_reach() {
    for (path, _label) in [
        (PathBuf::from("relative/root"), "relative"),
        (PathBuf::new(), "empty"),
    ] {
        let resolver = Resolver::new("fixture-app")
            .expect("resolver")
            .assign_environment(Environment::empty())
            .assign_resolver_entries(Vec::new())
            .assign_terminus(Terminus::Present(ResolvedRoot {
                path,
                provenance: Provenance::ExplicitDirectory,
            }));
        let error = resolver
            .resolve(DirectoryClass::State, None, None)
            .expect_err("invalid terminus root refused");
        assert!(
            matches!(
                error,
                ResolutionError::EmptyPath
                    | ResolutionError::RelativeStartDirectory(_)
            ),
            "unexpected error: {error:?}"
        );
    }
}

#[test]
fn empty_chain_reaches_terminus_immediately() {
    let fallback = temp_dir("chain-empty");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .assign_resolver_entries(Vec::new())
        .assign_terminus(Terminus::Present(ResolvedRoot {
            path: fallback.clone(),
            provenance: Provenance::ExplicitDirectory,
        }));
    let root = resolver
        .resolve(DirectoryClass::Cache, None, None)
        .expect("empty chain terminus root");
    assert_eq!(root.path, fallback);
}

/// A discoverer recording invocations, returning the start
/// directory as its base.
#[derive(Debug, Clone, Default)]
struct RecordingDiscoverer {
    calls: Arc<Mutex<Vec<PathBuf>>>,
}

impl Discoverer for RecordingDiscoverer {
    fn genus(&self) -> DiscovererGenus {
        DiscovererGenus::Vcs
    }
}

impl VcsDiscoverer for RecordingDiscoverer {
    fn validate_args(
        &self,
        _args: &BTreeMap<String, String>,
    ) -> Result<(), ResolutionError> {
        Ok(())
    }

    fn discover(
        &self,
        start: &Path,
        _args: &BTreeMap<String, String>,
    ) -> Result<Option<DiscoveredBase>, ResolutionError> {
        self.calls.lock().expect("calls").push(start.to_path_buf());
        Ok(Some(DiscoveredBase {
            path: start.to_path_buf(),
            provenance: Provenance::Discovery,
        }))
    }

    fn clone_box(&self) -> Box<dyn VcsDiscoverer> {
        Box::new(self.clone())
    }
}

/// A discoverer whose execution always fails with a typed
/// execution error (never genuine absence).
#[derive(Debug, Clone, Default)]
struct FailingDiscoverer;

impl Discoverer for FailingDiscoverer {
    fn genus(&self) -> DiscovererGenus {
        DiscovererGenus::Vcs
    }
}

impl VcsDiscoverer for FailingDiscoverer {
    fn validate_args(
        &self,
        _args: &BTreeMap<String, String>,
    ) -> Result<(), ResolutionError> {
        Ok(())
    }

    fn discover(
        &self,
        _start: &Path,
        _args: &BTreeMap<String, String>,
    ) -> Result<Option<DiscoveredBase>, ResolutionError> {
        Err(ResolutionError::GitFailed(
            "simulated discovery execution failure".to_string(),
        ))
    }

    fn clone_box(&self) -> Box<dyn VcsDiscoverer> {
        Box::new(self.clone())
    }
}

#[test]
fn env_winner_skips_discovery_execution() {
    let recorder = RecordingDiscoverer::default();
    let calls = recorder.calls.clone();
    let supplied_dir = temp_dir("chain-env-wins");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(recorder)
        .expect("register vcs")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty()
                .with("MYAPP_STATE_DIRECTORY", supplied_dir.clone()),
        );
    let root = resolver
        .resolve(DirectoryClass::State, None, Some(&supplied_dir))
        .expect("env winner");
    assert_eq!(root.path, supplied_dir);
    assert!(calls.lock().expect("calls").is_empty());
}

#[test]
fn malformed_reached_env_beats_invalid_arguments_single() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(approots::VcsDiscovererGit)
        .expect("register vcs")
        .discoverer_argument(
            approots::DiscovererGenus::Vcs,
            "bogus-key",
            "bogus-value",
        )
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty().with("MYAPP_STATE_DIRECTORY", ""),
        );
    let error = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("env refusal precedes argument trigger");
    assert!(matches!(error, ResolutionError::EmptyPath));
}

#[test]
fn valid_env_winner_loses_to_invalid_arguments_single() {
    let supplied_dir = temp_dir("chain-env-args");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(approots::VcsDiscovererGit)
        .expect("register vcs")
        .discoverer_argument(
            approots::DiscovererGenus::Vcs,
            "bogus-key",
            "bogus-value",
        )
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty().with("MYAPP_STATE_DIRECTORY", supplied_dir),
        );
    let error = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect_err("argument refusal beats env winner");
    assert!(matches!(
        error,
        ResolutionError::InvalidDiscovererArgument { .. }
    ));
}

#[cfg(not(windows))]
#[test]
fn no_appvar_chain_never_captures_declarations() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "")
        .assign_environment(home_env())
        .assign_resolver_entries(vec![entry(EntrySource::UserDirectory)]);
    let root = resolver
        .resolve(DirectoryClass::State, None, None)
        .expect("no capture means silent invalid declaration");
    assert_eq!(root.provenance, Provenance::DefaultUserDirectory);
}

#[test]
fn late_explicit_loses_to_declaration_error() {
    let explicit = temp_dir("chain-late-explicit");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![
            entry(EntrySource::AppvarDirectory),
            entry(EntrySource::ExplicitDirectory),
        ]);
    let error = resolver
        .resolve(DirectoryClass::State, Some(&explicit), None)
        .expect_err("declaration error preempts late explicit");
    assert!(matches!(
        error,
        ResolutionError::DuplicateEnvDeclaration(DirectoryClass::State)
    ));
}

#[test]
fn explicit_first_shortcut_skips_capture() {
    let explicit = temp_dir("chain-explicit-first");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(Environment::empty());
    let root = resolver
        .resolve(DirectoryClass::State, Some(&explicit), None)
        .expect("explicit-first wins without capture");
    assert_eq!(root.path, explicit);
    assert_eq!(root.provenance, Provenance::ExplicitDirectory);
}

#[test]
fn family_fail_entry_fails_bundle() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .assign_resolver_entries(vec![failing(EntrySource::Discovery)]);
    let error = resolver
        .resolve_partially_explicit(&PartialRoots::default(), None)
        .expect_err("family gap under Fail entry");
    assert!(matches!(
        error,
        ResolutionError::MissingEntry {
            source: EntrySource::Discovery
        }
    ));
}

#[test]
fn family_terminus_present_fills_gaps() {
    let fallback = temp_dir("chain-family-terminus");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .assign_environment(Environment::empty())
        .assign_resolver_entries(vec![entry(EntrySource::UserDirectory)])
        .assign_terminus(Terminus::Present(ResolvedRoot {
            path: fallback.clone(),
            provenance: Provenance::ExplicitDirectory,
        }));
    let bundle = resolver
        .resolve_partially_explicit(&PartialRoots::default(), None)
        .expect("terminus fills every gap");
    assert_eq!(bundle.configuration.path, fallback);
    assert_eq!(bundle.state.path, fallback);
    assert_eq!(bundle.cache.path, fallback);
    assert_eq!(bundle.data.path, fallback);
}

#[test]
fn family_invalid_arguments_beat_reached_malformed_env() {
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(approots::VcsDiscovererGit)
        .expect("register vcs")
        .discoverer_argument(
            approots::DiscovererGenus::Vcs,
            "bogus-key",
            "bogus-value",
        )
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty().with("MYAPP_STATE_DIRECTORY", ""),
        );
    let error = resolver
        .resolve_partially_explicit(&PartialRoots::default(), None)
        .expect_err("family arguments validate before fills");
    assert!(matches!(
        error,
        ResolutionError::InvalidDiscovererArgument { .. }
    ));
}

#[test]
fn family_earlier_discovery_error_preempts_later_malformed_env() {
    // Task 4.7 family sequencing: the first gap's discoverer
    // returns a typed EXECUTION error, which propagates before
    // the later gap's malformed environment value is ever
    // evaluated (no EmptyPath from the unreached State gap).
    let start = temp_dir("chain-family-early-error");
    let resolver = Resolver::new("fixture-app")
        .expect("resolver")
        .register_vcs(FailingDiscoverer)
        .expect("register vcs")
        .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
        .assign_environment(
            Environment::empty().with("MYAPP_STATE_DIRECTORY", ""),
        );
    let error = resolver
        .resolve_partially_explicit(&PartialRoots::default(), Some(&start))
        .expect_err("earlier gap execution failure wins");
    assert!(matches!(error, ResolutionError::GitFailed(_)));
}
