## MODIFIED Requirements

### Requirement: Directory classes

The library SHALL name the six directory classes `Configuration`, `State`, `Cache`, `Data`, `Temporary`, and `Execution` through the `DirectoryClass` type, consistent with the `distinct_directory_classes` option vocabulary.

#### Scenario: Class vocabulary is uniform

- **WHEN** a caller names a class for any resolution tier
- **THEN** the same `DirectoryClass` type and segment vocabulary apply across supplied, discovered, layered, and platform resolution.

#### Scenario: Ephemeral classes share the segment vocabulary

- **WHEN** a caller resolves the `Temporary` and `Execution` kinds through supplied, discovered, and platform tiers
- **THEN** the same `DirectoryClass` type and segment vocabulary apply, with default segments `temporary` and `execution`

### Requirement: Exact local_root composition and provenance

`local_root` SHALL compose exactly `<base>/<prefix>/<class-segment>/<application>` — with the default structure, prefix `.auxiliary` and class segments `configuration`, `state`, `cache`, `data`, `temporary`, `execution` — appending the application segment exactly once to the given base, and SHALL inherit the provenance of the `ResolvedRoot` supplied as its base rather than inventing one. Bases SHALL be absolute and non-empty, and on Windows SHALL NOT use ambient drive-relative or root-relative shapes: with no explicit-start parameter, unresolved bases are typed refusals — `EmptyPath` for empty, `RelativeStartDirectory` for relative, `InvalidName` for Windows ambient-dependent shapes — never propagated relative roots. Valid bases are propagated lexically and SHALL NOT be canonicalized. Rawness (not already application-namespaced) SHALL remain an unchecked caller precondition: `local_root` composes onto whatever valid base it is given, including a raw base that itself ends in the application name. A `platform_root` result is a complete root, not a `local_root` base, and `Resolver` SHALL never feed its completed platform-tier result into `local_root`. In `Resolver`, the discovered, supplied, and declared-environment-base tiers apply the local structure; exact directories (`ExplicitDirectory`, `AppvarDirectory`, and `Some` values) bypass composition as complete roots, and neither platform tier (user or site) SHALL have the structure applied to it (preserving the platform contract is a non-goal constraint on this change), and `distinct_directory_classes` SHALL affect only platform-tier results, never `local_root` compositions. The application namespace guarantees (validated literal name, no cross-call uniqueness promise) SHALL apply unchanged.

#### Scenario: Supplied base example

- **WHEN** a caller mates the default structure onto an absolute supplied base (POSIX example `/srv/inst1`; any absolute base on the host platform) for the state class of application `litrpg`
- **THEN** the result is that base joined with `.auxiliary/state/litrpg` (`/srv/inst1/.auxiliary/state/litrpg` on POSIX) with `ExplicitBase` provenance.

#### Scenario: Discovered examples

- **WHEN** the Git discoverer selects the common root `/repo` (`scope` = `Common`) for configuration, or the worktree root `/repo-wt` (`scope` = `Local`) for state (POSIX examples; any absolute discovered base on the host platform)
- **THEN** the results are those bases joined with `.auxiliary/configuration/<application>` and `.auxiliary/state/<application>` respectively, each with `Discovery` provenance; a Cargo-only discovered base likewise carries `Discovery` provenance. Anchor selection is the discoverer's `scope` option, and no VCS topology leaks into the provenance.

#### Scenario: Platform root is not a local_root base

- **WHEN** a caller holds a `platform_root` result (already ending in the application name)
- **THEN** that root is used as a complete root; `Resolver` never feeds its completed platform-tier result into `local_root`, and platform-tier results keep their exact platform paths and their provenance unchanged from whichever platform tier produced them (user: `SysvarUserDirectory`/`DefaultUserDirectory`; site: `SysvarSiteDirectory`/`DefaultSiteDirectory`).

#### Scenario: Declared environment base composes

- **WHEN** a caller mates the default structure onto an absolute base resolved from a declared base variable
- **THEN** the composed root reports `AppvarBase` provenance with composition identical to an explicit base, while a declared exact directory bypasses composition like `ExplicitDirectory`.

#### Scenario: Raw base ending in the application name still composes

- **WHEN** a caller mates the default structure onto an absolute raw base ending in the application name (POSIX example `/repo/litrpg`) for the state class of application `litrpg`
- **THEN** the result is that base joined with `.auxiliary/state/litrpg` (`/repo/litrpg/.auxiliary/state/litrpg` on POSIX): rawness is a caller precondition the library does not check, and composition appends the application segment exactly once relative to the given base.

#### Scenario: Unresolved bases are refused

- **WHEN** a caller mates the structure onto an empty, relative, or Windows ambient-dependent base
- **THEN** the library returns `EmptyPath`, `RelativeStartDirectory`, or `InvalidName` respectively instead of a propagated relative root.

#### Scenario: Ephemeral classes compose under a discovered base

- **WHEN** a caller resolves `Execution` against a discovered checkout root with the default structure
- **THEN** the library returns `<base>/.auxiliary/execution/<app>` with `Discovery` provenance, exactly like the durable classes

#### Scenario: Overridden ephemeral segment composes

- **WHEN** a caller overrides the `execution` segment of `LocalStructure` with a validated relative sequence and resolves `Execution` against a discovered base
- **THEN** that segment replaces the default in composition; invalid overrides (rooted, traversal) refuse identically to durable-class segments
