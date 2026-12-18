# git-discovery

## Purpose

Hardened Git checkout and linked-worktree discovery with explicit working directory, environment scrubbing, identity validation, and testable failure outcomes (including name-derivation fallback to generic names).

## Requirements

### Requirement: Explicit-topology Git discovery

Git topology (`worktree_root`, `common_worktree_root`, `git_common_dir`) SHALL be a private observation inside `VcsDiscovererGit`, used to select the single returned base; the public discovery output is that selected base only, chosen by the discoverer's `scope` option (`Common` selects the common worktree root, `Local` selects the current worktree root, and an omitted `scope` defaults to `Local`). The discoverer SHALL invoke `git rev-parse --show-toplevel` and `--git-common-dir` with an explicit working directory. Relative `--git-common-dir` output SHALL be resolved against the exact subprocess working directory (the explicit origin directory the command was invoked from), never against `worktree_root`. `common_worktree_root` SHALL be discovered without assuming `git_common_dir.parent()` is the owner: separate git dirs, submodules, bare common repositories, and missing main worktrees resolve to a supported topology or a typed unsupported outcome. Outputs SHALL use Git's default path format; the library SHALL NOT return `--path-format=absolute` (documented absolute-and-canonical) results as propagated roots, and SHALL distinguish Git's physical-path observations from caller-provided lexical aliases, which it preserves.

#### Scenario: Linked worktree distinguishes roots

- **WHEN** discovery runs inside a linked worktree
- **THEN** the private topology holds distinct worktree and common roots, and the `scope` option selects which one is returned as the base.

#### Scenario: Local state stays worktree-local in a linked worktree

- **WHEN** the Git discoverer runs inside a linked worktree with `scope` set to `Local` (or omitted) and the caller requests the state class
- **THEN** resolution anchors at the current worktree root, never the common worktree path.

#### Scenario: Independent clone collapses roots

- **WHEN** discovery runs in a normal clone or a clone made from another clone
- **THEN** the selected base is the same under either `scope` value.

#### Scenario: Unusable names fall back to generic

- **WHEN** a worktree or project directory name is non-UTF8 or missing
- **THEN** name derivation yields no name and callers fall back to a generic filename instead of failing.

#### Scenario: Nested invocation in a normal clone

- **WHEN** discovery is invoked from a nested subdirectory and `--git-common-dir` returns a relative path
- **THEN** the library resolves it against the invocation directory (yielding the checkout's real `.git`), never against the worktree root.

#### Scenario: Nested invocation in a linked worktree

- **WHEN** discovery is invoked from a nested subdirectory of a linked worktree
- **THEN** the selected base follows the `scope` option between the linked worktree root and its owner checkout root.

#### Scenario: Results are cwd-invariant

- **WHEN** discovery runs from the same explicit origin directory under two different process working directories
- **THEN** both runs return identical results, because the library never consults the implicit process working directory.

### Requirement: Hardened Git execution

The library SHALL scrub ambient Git environment influence using a defined prefix-based policy, with one deliberate narrowing-only passthrough: `GIT_CEILING_DIRECTORIES`, when set in the live process, SHALL be re-applied verbatim to the child Git environment after scrubbing (including empty or relative entries), so upward repository search follows Git's own ceiling algorithm — the origin directory itself is always checked, then ascent stops before entering the first ceiling-listed ancestor. A ceiling-forced cutoff SHALL be genuine discovery absence (flowing through the `Discovery` entry's absence action where a chain is assigned), never a failure outcome, and SHALL NOT convert an unsupported topology the ascent reaches before any ceiling boundary into absence; whichever the ascent reaches first (repository `.git`, submodule `.git` file, or ceiling boundary) decides. The passthrough SHALL be live-process-only: a caller-supplied resolution `Environment` never feeds subprocess environments, so ceiling values inside a supplied environment are inert. The library SHALL treat missing Git and failed commands as explicit outcomes, and define behavior for bare repositories and unusual common-directory layouts without trusting them silently. Prefix scrubbing is not isolation from arbitrary Git executable or configuration behavior: discovery is an observation, never an authorization.

#### Scenario: Contaminated environment does not divert resolution

- **WHEN** hostile `GIT_*` environment variables are present
- **THEN** discovery either still resolves the correct checkout or returns an explicit failure, never a diverted path.

#### Scenario: Application overrides survive scrubbing

- **WHEN** an application-namespaced override family is set alongside hostile `GIT_*` variables
- **THEN** prefix-based scrubbing removes only the `GIT_*` influence and the whole application override family (every variable under the application's own prefix) remains in effect, without the library knowing any application's prefix.

#### Scenario: Ceiling above the repository does not block discovery

- **WHEN** discovery runs from a nested subdirectory with `GIT_CEILING_DIRECTORIES` naming an ancestor above the repository root
- **THEN** discovery resolves the repository root normally, matching direct Git under the same scrub policy

#### Scenario: Ceiling at the repository root hides it from deeper starts

- **WHEN** discovery runs from a subdirectory below the repository root with the ceiling naming the repository root
- **THEN** discovery reports genuine absence (ascent stops before entering the root), matching direct Git

#### Scenario: Ceiling equal to the origin directory still finds the repository

- **WHEN** discovery runs with the ceiling naming the origin directory itself, including when the origin directory is the repository root
- **THEN** discovery still resolves the repository, because the origin directory is always checked and ascent continues above it

#### Scenario: Intermediate ceiling stops the ascent

- **WHEN** the ceiling names an ancestor of the origin directory that lies below the repository root
- **THEN** discovery reports genuine absence, matching direct Git

#### Scenario: Linked worktree root versus nested starts under a ceiling

- **WHEN** the ceiling names the linked worktree root and discovery starts at that root
- **THEN** discovery resolves the worktree (origin always checked); starting from a nested subdirectory under the same ceiling instead reports genuine absence

#### Scenario: Submodule outcome follows ascent order

- **WHEN** discovery starts at an absorbed submodule directory under a ceiling
- **THEN** the submodule `.git` file is reached first and resolution returns `UnsupportedTopology`; starting below the submodule with the ceiling at the submodule root instead reports genuine absence before the `.git` file is reached

### Requirement: Optional Cargo identity validation

The Cargo devfile discoverer SHALL operate in exactly one of two modes per resolution. At a selected VCS base, it SHALL validate the marker at that base only: the root `Cargo.toml` at the base, with no upward search beyond the base and no descent into nested member manifests; a missing marker at the selected base, an unreadable or malformed marker, a virtual-workspace manifest, or a `[package].name` that does not match the expected identity (the discovery-context application name, or the explicit expected-name argument when supplied) SHALL each be a typed error, never a fallthrough and never resolution beneath a foreign or wrong project root. Without a VCS discoverer registered, it SHALL search upward from the explicit origin directory to the filesystem root, the nearest `Cargo.toml` winning, validating identity at the containing directory it proposes as base; finding no marker SHALL mean the discovered tier is absent (ordinary fallthrough), not an error.

#### Scenario: Foreign checkout is refused

- **WHEN** discovery finds a checkout whose package name does not match the requested marker
- **THEN** the library returns an explicit identity failure and no path.

#### Scenario: Marker walk lands on the workspace root

- **WHEN** identity validation examines a selected VCS base whose root manifest declares the workspace/package
- **THEN** it validates that root manifest, never a nested member manifest.

#### Scenario: Nested or virtual workspace does not escape

- **WHEN** a selected VCS base holds a virtual manifest without a root package, or a proposed standalone base does
- **THEN** the library returns a typed undetermined/virtual outcome and never resolves state or configuration against the wrong project root.

#### Scenario: Missing marker at a selected VCS base is typed

- **WHEN** a VCS base is selected and no `Cargo.toml` exists at that base while the Cargo devfile discoverer is registered
- **THEN** the library returns a typed unreadable/missing-marker error instead of treating the base as validated or falling through.

#### Scenario: Standalone search follows physical ancestry

- **WHEN** the explicit origin contains `..` segments or symlinked components, with markers at both a lexical ancestor and the physical ancestor
- **THEN** the search steps upward to the filesystem parent named by `..` rather than textual component stripping, selects the marker at the physical ancestor, and returns the base in its semantic (non-canonicalized) form.

#### Scenario: Standalone search refuses a dangling marker

- **WHEN** the nearest candidate marker entry exists but cannot be read (for example a symlink whose target is missing) while a matching marker exists at an ancestor
- **THEN** the library returns a typed unreadable-marker fault instead of walking past the entry to the ancestor; only a genuinely missing entry continues the upward search.

### Requirement: Lexically-contained joins with typed ambiguity

The library SHALL check every joined segment against a token grammar (non-empty; no native separator; no Windows prefix or alternate-data-stream colon; no NUL; never `.` or `..`) before joining, and SHALL report ambiguity from canonical comparison as a typed error rather than silently picking the first match. Supplied full roots stay distinct from joined single-token names. Canonical comparison resolves symlinks for detection only; its result SHALL NOT be returned or propagated as a resolved path.

#### Scenario: Crafted segment cannot escape its slot

- **WHEN** a caller-supplied name contains a separator or traversal-only value
- **THEN** the library rejects it before any path join.

#### Scenario: Symlink-collapsed candidates are an error

- **WHEN** canonical comparison collapses two candidate directories to the same target
- **THEN** the library returns a typed ambiguity error instead of resolving to either.

### Requirement: Discoverer genera and arguments

The library SHALL organize discoverers by a closed `DiscovererGenus` enum (initially `Vcs` and `Devfile`) and SHALL hold at most one discoverer per genus in a resolver, so the genus unambiguously addresses argument routing. Callers SHALL pass per-genus string arguments (for example `.discoverer_argument(DiscovererGenus::Vcs, "scope", "common")`); each discoverer SHALL deserialize its arguments into its own typed options and SHALL reject unknown keys or values with a typed error naming the discoverer, key, and value. The core interface SHALL NOT define a scope enum: anchor selection is the installed VCS discoverer's own option (for the Git discoverer, `scope` deserializes to `Scope::{Common, Local}`).

#### Scenario: Arguments route by genus

- **WHEN** a caller passes a `scope` argument for `DiscovererGenus::Vcs` while a devfile discoverer is also registered
- **THEN** only the VCS discoverer consumes the argument; any same-named devfile option is unaffected.

#### Scenario: Unknown discoverer argument is a typed error

- **WHEN** a caller passes a key or value the installed discoverer does not define
- **THEN** the library returns a typed error naming the discoverer, key, and value instead of ignoring it.

#### Scenario: Second discoverer in a genus is refused

- **WHEN** a caller registers a second discoverer for a genus that already has one
- **THEN** the library refuses the registration rather than silently replacing or chaining discoverers.

### Requirement: Git discoverer behind the generalized interface

The library SHALL provide `VcsDiscovererGit`, implementing the existing hardened Git discovery contract (explicit working directory, prefix environment scrubbing, typed failure outcomes, identity validation) behind the discoverer interface, returning a single discovered base per discovery. There SHALL be no direct Git entry point beside the discoverer: registering `VcsDiscovererGit` is the caller's signal that Git discovery is wanted. Git anchor-scope selection (local versus common worktree root) SHALL remain discoverer-internal state selected through the discoverer's `scope` argument; the scope type SHALL NOT be part of the generic framework interface — it SHALL be crate-private with no generic re-export (downstream scope selection uses the `SCOPE_*` constants through discoverer arguments), and generic resolution entries SHALL name discovery without a scope payload. A devfile discoverer SHALL act as both discoverer and validator: given a VCS base it validates that its marker files are present at that base and that the project identity inside matches the application name supplied through the discovery context (or an explicit expected-name argument); with no VCS discoverer registered it searches upward from the origin directory for its marker and proposes the containing directory as the base (a registered VCS discoverer reporting genuine absence is not this case: the discovered tier is then absent and no standalone search runs). An identity mismatch SHALL be a typed error, never a fallthrough.

#### Scenario: Git discoverer yields a single base

- **WHEN** the Git discoverer runs inside a linked worktree with its `scope` option set to `Common`
- **THEN** the discovery returns the common worktree root as the single base, and development resolution anchors there without the core interface naming Git topology.

#### Scenario: Devfile discoverer validates identity at a VCS base

- **WHEN** the Cargo devfile discoverer is given a VCS base whose `Cargo.toml` names a different package than the application name in the discovery context
- **THEN** the library returns a typed identity-mismatch error and does not fall through to another base.

### Requirement: Discovery state machine

When a `Discovery` entry is reached, discovery SHALL proceed by registered genera, in this order, after argument validation. Genuine absence then follows the reached entry's absence action under an assigned chain (rather than unconditional fallthrough); under the default chain the fallthrough scenarios below apply unchanged. (1) Arguments for every genus SHALL be validated and deserialized before any discoverer executes, covering every registered discoverer's effective bag including an implicitly empty bag when the caller supplied none: an argument bag for a genus with no registered discoverer, an unknown key, or an invalid value SHALL be a typed error at that point, and no discovery work SHALL have run. (2) With no discoverer registered, the discovered tier is absent. (3) With a VCS discoverer registered, it runs at the explicit origin: a selected base proceeds to step (4); genuine absence of a repository means the discovered tier is absent and resolution follows the reached entry's absence action (default chain: falls through by precedence), and the devfile discoverer SHALL NOT then run a standalone search; executable-unavailable, command-failure, and unsupported-topology outcomes SHALL propagate as typed errors and SHALL NOT fall through to devfile search or platform roots. (4) With a base selected and a devfile discoverer registered, the devfile discoverer validates at that base only, under the Cargo identity requirement's typed outcomes. (5) With only a devfile discoverer registered, it runs its standalone upward search; a validated marker yields the base, and no marker means the discovered tier is absent. Registration of a discoverer is the only opt-in: argument bags never cause a discoverer to be treated as registered, and discoverers never execute for a resolution whose explicit-root tier already decided the result.

#### Scenario: No discoverer means no discovery

- **WHEN** a resolver with no discoverer registered resolves inside a checkout under the default chain with no higher-precedence supplied root
- **THEN** the platform tier supplies the result and no discoverer executes.

#### Scenario: Git failure never becomes a Cargo or platform fallback

- **WHEN** a registered Git discoverer fails with executable-unavailable, command failure, or unsupported topology
- **THEN** the typed error propagates and neither the Cargo search nor the platform tier is consulted for a discovered result.

#### Scenario: Git absence skips the standalone Cargo search

- **WHEN** a registered Git discoverer reports genuine absence of a repository and a Cargo devfile discoverer is also registered
- **THEN** the discovered tier is absent and resolution falls through by precedence without an upward Cargo search.

#### Scenario: Argument validation precedes discovery

- **WHEN** a caller supplies an argument bag for an unregistered genus, or an invalid value for a registered discoverer, and then resolves
- **THEN** the typed argument error returns before any subprocess, marker search, or filesystem discovery work runs.

#### Scenario: Implicitly empty bags are validated

- **WHEN** a registered discoverer requires an argument the caller never supplied, and a resolution runs with no bag for that genus
- **THEN** its typed argument refusal returns before that discoverer — or any later discoverer — executes.
