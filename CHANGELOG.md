# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.6.0] - 2026-12-17

### Added

- Ephemeral directory classes `Temporary` (conventional temp
  directory) and `Execution` (per-user runtime directory, lifetime
  distinct from durable state), resolvable through every tier like
  the durable classes.
- Generalized site tier: `SysvarSiteDirectory` and
  `DefaultSiteDirectory` provenance plus a terminal
  `EntrySource::SiteDirectory` chain entry (appended to the default
  chain after `UserDirectory`). Site roots derive per platform for
  every class — XDG system lists and FHS locations on Linux,
  `/Library/...` on macOS, `ProgramData` and `{SystemRoot}\Temp` on
  Windows — in live and supplied modes. `platform_root` and
  `platform_root_with_environment` resolve user tier then site tier.

### Changed

- **BREAKING**: `Provenance` gains `SysvarSiteDirectory` and
  `DefaultSiteDirectory`; `EntrySource` gains `SiteDirectory`;
  `DirectoryClass` gains `Temporary` and `Execution`;
  `PartialRoots` (an input type supporting `Default`) and
  `ResolvedRoots` (an output type with no `Default`) gain
  `temporary`/`execution` fields, and `LocalStructure` gains
  `temporary`/`execution` segment fields; input struct literals
  must add the fields or spread `..Default::default()`.
  Exhaustive matches need new arms.
- **BREAKING**: `Resolver::resolve_partially_explicit` is renamed
  to `resolve_family`, the `local_structure` builder is
  renamed to `assign_local_structure` (matching the other
  `assign_*` builders), and `ResolutionError::RelativeStartDirectory`
  is renamed to `RelativeOriginDirectory`. The `start` parameter
  of `resolve`, `resolve_family`, and the discoverer traits is
  renamed to `origin` (parameter name only; calls are positional).
- Default-chain reach extension: user-tier absence now reaches
  the site tier instead of terminating. A supplied empty
  environment therefore resolves site constants on Linux/macOS
  (previously `Unavailable` for every class); on Windows every
  site row is input-derived, so supplied-empty still terminates
  `Unavailable`, as does `Execution` wherever its runtime input
  is absent or invalid. Family bundles now fail atomically with
  `Unavailable(Execution)` when the Execution gap cannot fill
  (for example Windows with no origin) unless supplied explicitly
  or via an earlier chain entry or present terminus.

## [0.5.0] - 2026-12-16

### Added

- Caller-supplied `Environment` input: `Environment::empty` /
  `from_process` construction with `with` / `without` tweaks,
  `Resolver::assign_environment`, and `platform_root_with_environment`.
  A supplied environment is authoritative over the live process for
  platform derivation and declared-variable capture (absence masks
  live values; no merging, no process-environment mutation); live
  mode and subprocess environments are unchanged. Bounded parity
  divergences in supplied mode: no passwd fallback on Unix,
  hand-derived `APPDATA`/`LOCALAPPDATA` on Windows, and exact-case
  name matching on every platform.
- Configurable resolution chain: `Resolver::assign_resolver_entries`
  and `Resolver::assign_terminus`, with `ResolverEntry`, `EntrySource`,
  `AbsenceAction`, and `Terminus`. Entries execute in order; each
  reached entry either supplies a root or is absent per its absence
  action (`Continue` by default, or `Fail`).
- Git discovery honors `GIT_CEILING_DIRECTORIES`: the live value is
  re-applied verbatim after the `GIT_*` prefix scrub (a
  narrowing-only passthrough), so upward search follows Git's own
  ceiling algorithm and ceiling-forced absence is genuine absence.
  All other `GIT_*` variables remain scrubbed.

### Changed

- **BREAKING**: `Scope` is no longer part of the public API (it is
  crate-private); code naming `approots::Scope` must be updated.
  The approved replacements are `Resolver::discoverer_argument` and
  the `VcsDiscovererGit` `SCOPE_*` constants.
  `ResolutionError::MissingEntry` is a new variant: downstream
  exhaustive matches on `ResolutionError` need a new arm.
- Default-chain ordering changed in enumerated cases: valid exact
  environment directory plus malformed layout base plus invalid
  discoverer arguments now returns the argument error instead of the
  base error (the bundle still fails with a typed refusal); with
  valid arguments, a valid exact directory now **succeeds** over a
  malformed layout base, because the base entry is never reached —
  the previous barrier refused that combination, and the malformed
  base now errors only when its entry is actually reached. In
  family resolution, argument validation and an earlier gap's
  execution failure now precede a later gap's malformed environment
  value, which is never reached.

## [0.4.1] - 2026-11-21

### Fixed

- Exact directory beats layout base when one class declares both
  environment shapes, with fail-fast validation of the unused
  shape: precedence is now caller-supplied explicit root, declared
  exact directory, declared layout base, discovery result,
  platform-standard root.
- `DuplicateEnvDeclaration` now fires only for two declarations with
  the same shape for one class; declaring both shapes is allowed.

## [0.4.0] - 2026-11-20

### Changed

- **BREAKING**: the closed provenance vocabulary is renamed to a
  source-first series: `CallerProvided` → `ExplicitDirectory`,
  `SuppliedDirectory` → `ExplicitBase`,
  `DevelopmentCommon`/`DevelopmentWorktree` → `Discovery`,
  `PlatformEnvironment` → `SysvarUserDirectory`,
  `PlatformDefault` → `DefaultUserDirectory`. Resolved paths are
  unchanged; only the reported values change, and downstream
  exhaustive matches must be updated.

### Added

- Opt-in per-class environment overrides: `Resolver::env_directory`
  and `Resolver::env_base` declare one variable per class, read once
  with native preservation. Precedence is explicit → environment →
  discovery → platform, reported as `AppvarDirectory`/`AppvarBase`.
  An unset variable falls through; a zero-length value is an
  `EmptyPath` refusal rather than silent absence.

## [0.3.0] - 2026-11-14

### Added

- Validated subpath appendages: `ResolvedRoot::join` derives subpaths
  beneath a resolved root from caller-supplied segments, enforcing the
  shared token grammar with first-offender errors, appending at the
  byte level so the receiver survives literally, and inheriting the
  receiver's provenance unchanged.

## [0.2.0] - 2026-11-09

### Added

- Family partial-explicit resolution: `PartialRoots` input and
  per-kind `ResolvedRoot` output structs plus
  `Resolver::resolve_partially_explicit`, validating supplied
  complete directories per kind and filling gaps through discovery
  or platform defaults.

## [0.1.1] - 2026-11-09

### Changed

- Rewrite the README introduction in plain language and add a usage
  example.

## [0.1.0] - 2026-11-08

### Added

- Initial release: caller-driven, read-only directory resolution with
  explicit, discovered, and platform tiers plus provenance reporting.
- Git checkout discovery with shared-vs-local scope and `Cargo.toml`
  identity validation.
- `LocalStructure` composition, per-genus discoverers, closed
  configuration layer lists, and shared name sanitization.
- Platform-standard roots on Linux, macOS, and Windows with an opt-in
  distinct-directory-classes layout.
