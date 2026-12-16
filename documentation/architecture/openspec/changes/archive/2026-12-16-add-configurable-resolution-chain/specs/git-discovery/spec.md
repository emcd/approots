## MODIFIED Requirements

### Requirement: Git discoverer behind the generalized interface

The library SHALL provide `VcsDiscovererGit`, implementing the existing hardened Git discovery contract (explicit working directory, prefix environment scrubbing, typed failure outcomes, identity validation) behind the discoverer interface, returning a single discovered base per discovery. There SHALL be no direct Git entry point beside the discoverer: registering `VcsDiscovererGit` is the caller's signal that Git discovery is wanted. Git anchor-scope selection (local versus common worktree root) SHALL remain discoverer-internal state selected through the discoverer's `scope` argument; the scope type SHALL NOT be part of the generic framework interface — it SHALL be crate-private with no generic re-export (downstream scope selection uses the `SCOPE_*` constants through discoverer arguments), and generic resolution entries SHALL name discovery without a scope payload. A devfile discoverer SHALL act as both discoverer and validator: given a VCS base it validates that its marker files are present at that base and that the project identity inside matches the application name supplied through the discovery context (or an explicit expected-name argument); with no VCS discoverer registered it searches upward from the start directory for its marker and proposes the containing directory as the base (a registered VCS discoverer reporting genuine absence is not this case: the discovered tier is then absent and no standalone search runs). An identity mismatch SHALL be a typed error, never a fallthrough.

#### Scenario: Git discoverer yields a single base

- **WHEN** the Git discoverer runs inside a linked worktree with its `scope` option set to `Common`
- **THEN** the discovery returns the common worktree root as the single base, and development resolution anchors there without the core interface naming Git topology.

#### Scenario: Devfile discoverer validates identity at a VCS base

- **WHEN** the Cargo devfile discoverer is given a VCS base whose `Cargo.toml` names a different package than the application name in the discovery context
- **THEN** the library returns a typed identity-mismatch error and does not fall through to another base.


### Requirement: Discovery state machine

When a `Discovery` entry is reached, discovery SHALL proceed by registered genera, in this order, after argument validation. Genuine absence then follows the reached entry's absence action under an assigned chain (rather than unconditional fallthrough); under the default chain the fallthrough scenarios below apply unchanged. (1) Arguments for every genus SHALL be validated and deserialized before any discoverer executes, covering every registered discoverer's effective bag including an implicitly empty bag when the caller supplied none: an argument bag for a genus with no registered discoverer, an unknown key, or an invalid value SHALL be a typed error at that point, and no discovery work SHALL have run. (2) With no discoverer registered, the discovered tier is absent. (3) With a VCS discoverer registered, it runs at the explicit start: a selected base proceeds to step (4); genuine absence of a repository means the discovered tier is absent and resolution follows the reached entry's absence action (default chain: falls through by precedence), and the devfile discoverer SHALL NOT then run a standalone search; executable-unavailable, command-failure, and unsupported-topology outcomes SHALL propagate as typed errors and SHALL NOT fall through to devfile search or platform roots. (4) With a base selected and a devfile discoverer registered, the devfile discoverer validates at that base only, under the Cargo identity requirement's typed outcomes. (5) With only a devfile discoverer registered, it runs its standalone upward search; a validated marker yields the base, and no marker means the discovered tier is absent. Registration of a discoverer is the only opt-in: argument bags never cause a discoverer to be treated as registered, and discoverers never execute for a resolution whose explicit-root tier already decided the result.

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
