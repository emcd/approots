//! `GIT_CEILING_DIRECTORIES` honoring: approots discovery must
//! match Git's own ceiling algorithm (the origin directory is
//! always checked; ascent stops before entering any
//! ceiling-listed ancestor). Every case runs in a spawned child
//! with a fixture-owned live environment (theory: never mutate
//! the runner's process environment) and is cross-checked
//! against a direct-Git oracle run under the identical
//! scrub/config policy with only the ceiling added.

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use approots::{DirectoryClass, Environment, Provenance, ResolutionError};

use common::*;

/// Direct-Git oracle: `rev-parse --show-toplevel` from `origin`
/// under the library's scrub policy (GIT_* blast,
/// `GIT_CONFIG_NOSYSTEM=1`, explicit cwd), re-applying the LIVE
/// ceiling verbatim exactly as the library spawn does.
fn oracle_found(origin: &Path) -> bool {
    let mut command = Command::new("git");
    command
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(origin);
    let mut ceiling = None;
    for (key, value) in std::env::vars_os() {
        if key == "GIT_CEILING_DIRECTORIES" {
            ceiling = Some(value);
        }
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&key);
        }
    }
    command.env("GIT_CONFIG_NOSYSTEM", "1");
    if let Some(value) = ceiling {
        command.env("GIT_CEILING_DIRECTORIES", value);
    }
    command.output().expect("oracle git").status.success()
}

fn child_resolve(
    origin: &Path,
) -> Result<approots::ResolvedRoot, ResolutionError> {
    git_resolver("fixture-app").resolve(
        DirectoryClass::State,
        None,
        Some(origin),
    )
}

#[test]
fn ceiling_oracle_parity() {
    const CASE: &str = "ceiling-oracle";
    const TEST: &str = "ceiling_oracle_parity";
    if is_child(CASE) {
        let origin = PathBuf::from(var("APPROOTS_CEIL_ORIGIN"));
        let expect = var("APPROOTS_CEIL_EXPECT");
        let root = PathBuf::from(var("APPROOTS_CEIL_ROOT"));
        match expect.as_str() {
            // Parity mode: whatever the oracle decides, approots
            // discovery agrees (found via Discovery, or genuine
            // absence falling through past the repository).
            "oracle" => {
                let oracle = oracle_found(&origin);
                let resolved = child_resolve(&origin);
                match resolved {
                    Ok(found) => {
                        assert!(oracle, "approots found but oracle refused");
                        assert_eq!(found.provenance, Provenance::Discovery);
                    },
                    Err(error) => {
                        assert!(
                            !oracle,
                            "oracle found but approots refused: {error}"
                        );
                        assert!(
                            matches!(error, ResolutionError::Unavailable(_)),
                            "absence must fall through, got {error}"
                        );
                    },
                }
            },
            "found" => {
                assert!(oracle_found(&origin), "oracle must find the repo");
                let resolved =
                    child_resolve(&origin).expect("discovery finds");
                assert_eq!(resolved.provenance, Provenance::Discovery);
                assert_eq!(
                    resolved.path,
                    root.join(".auxiliary/state/fixture-app")
                );
            },
            "absent" => {
                assert!(!oracle_found(&origin), "oracle must refuse");
                let resolved = child_resolve(&origin)
                    .expect("genuine absence falls through");
                assert_ne!(resolved.provenance, Provenance::Discovery);
                assert!(
                    !resolved.path.starts_with(root.join(".auxiliary")),
                    "must not bind the ceiling-hidden checkout: {}",
                    resolved.path.display()
                );
            },
            "unsupported" => {
                let error = child_resolve(&origin)
                    .expect_err("submodule stays typed-unsupported");
                assert!(
                    matches!(error, ResolutionError::UnsupportedTopology(_)),
                    "got {error}"
                );
            },
            other => panic!("unknown expectation {other}"),
        }
        return;
    }

    let repo = git_repo("ceiling-feeds");
    let nested = repo.join("child/deep");
    fs::create_dir_all(&nested).expect("nested dirs");

    let linked_parent = temp_dir("ceiling-linked-parent").join("linked");
    let linked_arg = linked_parent.to_string_lossy().to_string();
    git(&repo, &["worktree", "add", "-q", &linked_arg]);
    let linked_nested = linked_parent.join("deep/nest");
    fs::create_dir_all(&linked_nested).expect("linked nested dirs");

    let sub_src = git_repo("ceiling-sub-src");
    let sub_parent = git_repo("ceiling-sub-parent");
    let sub_src_arg = sub_src.to_string_lossy().to_string();
    git(
        &sub_parent,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            &sub_src_arg,
            "sub",
        ],
    );
    git(&sub_parent, &["commit", "-aqm", "add submodule"]);
    let submodule = sub_parent.join("sub");
    let submodule_deep = submodule.join("inner/deep");
    fs::create_dir_all(&submodule_deep).expect("submodule deep dirs");

    let above_repo = repo.parent().expect("repo parent").to_path_buf();
    let scenarios: Vec<(&str, PathBuf, Option<PathBuf>, &str, PathBuf)> = vec![
        // (label, origin, ceiling, expect, root)
        (
            "above-root",
            nested.clone(),
            Some(above_repo),
            "found",
            repo.clone(),
        ),
        (
            "at-root",
            nested.clone(),
            Some(repo.clone()),
            "absent",
            repo.clone(),
        ),
        (
            "intermediate",
            nested.clone(),
            Some(repo.join("child")),
            "absent",
            repo.clone(),
        ),
        (
            "ceiling-is-origin",
            nested.clone(),
            Some(nested.clone()),
            "found",
            repo.clone(),
        ),
        (
            "origin-is-root",
            repo.clone(),
            Some(repo.clone()),
            "found",
            repo.clone(),
        ),
        (
            "linked-root",
            linked_parent.clone(),
            Some(linked_parent.clone()),
            "found",
            linked_parent.clone(),
        ),
        (
            "linked-nested-at-root",
            linked_nested.clone(),
            Some(linked_parent.clone()),
            "absent",
            linked_parent.clone(),
        ),
        (
            "linked-nested-above",
            linked_nested.clone(),
            Some(linked_parent.parent().expect("linked parent").to_path_buf()),
            "found",
            linked_parent.clone(),
        ),
        (
            "submodule-at-root",
            submodule.clone(),
            Some(sub_parent.parent().expect("sub parent").to_path_buf()),
            "unsupported",
            submodule.clone(),
        ),
        (
            "submodule-below-ceiling",
            submodule_deep.clone(),
            Some(submodule.clone()),
            "absent",
            submodule.clone(),
        ),
        ("unset-ceiling", nested.clone(), None, "found", repo.clone()),
    ];

    let home = fixture_home();
    for (label, origin, ceiling, expect, root) in &scenarios {
        let mut vars: Vec<(String, Option<std::ffi::OsString>)> = vec![
            (
                "APPROOTS_CEIL_ORIGIN".to_string(),
                Some(origin.as_os_str().to_os_string()),
            ),
            (
                "APPROOTS_CEIL_EXPECT".to_string(),
                Some(expect.to_string().into()),
            ),
            (
                "APPROOTS_CEIL_ROOT".to_string(),
                Some(root.as_os_str().to_os_string()),
            ),
            ("HOME".to_string(), Some(home.as_os_str().to_os_string())),
        ];
        for key in [
            "XDG_STATE_HOME",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_DATA_HOME",
        ] {
            vars.push((key.to_string(), None));
        }
        match ceiling {
            Some(path) => vars.push((
                "GIT_CEILING_DIRECTORIES".to_string(),
                Some(path.as_os_str().to_os_string()),
            )),
            None => vars.push(("GIT_CEILING_DIRECTORIES".to_string(), None)),
        }
        assert_child_ok(
            spawn_self(TEST, CASE, &vars),
            &format!("ceiling scenario {label}"),
        );
    }

    // Hostile ceiling values: parity with the oracle, whatever
    // Git decides (relative entries, empty list).
    for (label, value) in [
        ("relative-entry", "relative/path"),
        ("empty-value", ""),
        ("empty-elements", "::"),
    ] {
        let vars: Vec<(String, Option<std::ffi::OsString>)> = vec![
            (
                "APPROOTS_CEIL_ORIGIN".to_string(),
                Some(nested.as_os_str().to_os_string()),
            ),
            (
                "APPROOTS_CEIL_EXPECT".to_string(),
                Some("oracle".to_string().into()),
            ),
            (
                "APPROOTS_CEIL_ROOT".to_string(),
                Some(repo.as_os_str().to_os_string()),
            ),
            ("HOME".to_string(), Some(home.as_os_str().to_os_string())),
            (
                "GIT_CEILING_DIRECTORIES".to_string(),
                Some(value.to_string().into()),
            ),
        ];
        assert_child_ok(
            spawn_self(TEST, CASE, &vars),
            &format!("ceiling hostile scenario {label}"),
        );
    }
}

#[test]
fn supplied_ceiling_never_reaches_subprocess() {
    const CASE: &str = "ceiling-snapshot";
    const TEST: &str = "supplied_ceiling_never_reaches_subprocess";
    if is_child(CASE) {
        let repo = PathBuf::from(var("APPROOTS_CEIL_REPO"));
        let origin = PathBuf::from(var("APPROOTS_CEIL_ORIGIN"));
        // The snapshot carries a ceiling at the repository root
        // that WOULD hide the repository from this nested origin
        // if it ever reached the subprocess; the live environment
        // has the variable removed, so discovery must find the
        // checkout normally. (Starting AT the root could not
        // distinguish the cases: Git always checks the origin
        // directory itself, ceiling or not.)
        let resolver = git_resolver("fixture-app").assign_environment(
            Environment::empty()
                .with(
                    "GIT_CEILING_DIRECTORIES",
                    repo.as_os_str().to_os_string(),
                )
                .with("HOME", "/home/fixture"),
        );
        let resolved = resolver
            .resolve(DirectoryClass::State, None, Some(&origin))
            .expect("snapshot ceiling is inert");
        assert_eq!(resolved.provenance, Provenance::Discovery);
        assert_eq!(resolved.path, repo.join(".auxiliary/state/fixture-app"));
        return;
    }
    let repo = git_repo("ceiling-snapshot-repo");
    let nested = repo.join("child/deep");
    fs::create_dir_all(&nested).expect("nested dirs");
    let vars: Vec<(String, Option<std::ffi::OsString>)> = vec![
        (
            "APPROOTS_CEIL_REPO".to_string(),
            Some(repo.as_os_str().to_os_string()),
        ),
        (
            "APPROOTS_CEIL_ORIGIN".to_string(),
            Some(nested.as_os_str().to_os_string()),
        ),
        ("GIT_CEILING_DIRECTORIES".to_string(), None),
    ];
    assert_child_ok(spawn_self(TEST, CASE, &vars), "snapshot ceiling");
}
