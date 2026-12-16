# family-resolution

## Purpose

Whole-family resolution with per-kind complete-or-missing roots: one call validates a caller-packaged family and fills its gaps through the normal chain.

## Requirements

### Requirement: Family partial-explicit resolution

The library SHALL provide family input/output structs and a `Resolver::resolve_partially_explicit` method settling all four directory classes in one call. Resolution proceeds in ordered phases: (1) validate every `Some` field exactly like the explicit tier — absolute and non-empty, refusing Windows ambient-dependent shapes, joining a relative value against `start` (typed error when relative with no start); (2) if all four kinds are supplied, return the bundle with `ExplicitDirectory` provenance throughout without consulting the environment at all, without validating discoverer arguments, and without executing any discovery; (3) determine the eligible gap set (the `None` kinds) and — only when the assigned chain contains an `Appvar*` entry — run declaration checks plus capture for those gap kinds; a chain with no `Appvar*` entry skips capture entirely (declaration problems for gaps then never surface). Declarations for `Some` kinds are never captured, so a malformed value or declaration for a supplied kind stays silent; (4) validate discoverer arguments even when the environment tier will supply a gap root; (5) fill each gap by executing the resolver's assigned resolution chain for that kind, reusing one capture with a single read per distinct variable name. Environment values validate when their entry is reached during a gap's chain execution (see `env-overrides` reach validation); a reached malformed value fails the whole bundle with its typed refusal, and no partial bundle is returned. Under the default chain, a `None` value with no `start` SHALL use the environment tier when a declared variable for that class holds an absolute value needing no `start`; when no declared variable for the kind is set it SHALL fall back to platform; when a declared value is zero-length, relative, or otherwise malformed the typed refusal returns instead of any fallback. Under an assigned chain, entry presence and order govern instead (an assigned chain may omit the env or platform entries entirely). The ambient working directory is never consulted. The output bundle SHALL carry one `ResolvedRoot` per class with per-kind provenance from the tier that supplied it.

#### Scenario: Complete family validates and gaps fill

- **WHEN** a caller supplies complete Configuration and State directories (`~/.config/agentmux-rnd`, `~/.local/state/agentmux-rnd`) with Cache and Data missing
- **THEN** the supplied kinds validate and report `ExplicitDirectory` while Cache and Data resolve through discovery or platform, all in one returned bundle.

#### Scenario: Gap fills from declared environment

- **WHEN** a `None` kind declares an exact directory holding a valid absolute value (supplied kinds mask their declarations entirely)
- **THEN** the bundle carries that exact directory with `AppvarDirectory` provenance for the kind.

#### Scenario: Gap fills from environment without start

- **WHEN** under the default chain no `start` is supplied and a `None` kind declares an exact directory holding a valid absolute value
- **THEN** the environment tier supplies that exact directory with `AppvarDirectory` provenance instead of the platform fallback. (An assigned chain that omits or reorders the env/platform entries governs instead.)

#### Scenario: Family gap prefers exact directory over layout base

- **WHEN** a gap kind declares both an exact directory and a layout base holding valid absolute values (supplied kinds mask their declarations entirely)
- **THEN** the bundle carries the exact directory with `AppvarDirectory` provenance for the kind.

#### Scenario: Malformed relative environment with no start is an error

- **WHEN** no `start` is supplied and a gap kind's declared variable holds a relative value reached by its chain
- **THEN** the typed refusal returns instead of the platform fallback, and no bundle is returned.

#### Scenario: Reached malformed gap environment fails the bundle

- **WHEN** a gap kind's declared variable is malformed and its chain reaches the env entry
- **THEN** the typed refusal returns and no bundle is returned, even though other kinds resolved cleanly.

#### Scenario: Valid roots never mask a reached malformed environment

- **WHEN** Configuration is supplied complete while the Cache gap's declared variable is malformed and reached
- **THEN** the typed refusal returns instead of a bundle with a resolved Configuration.

#### Scenario: Invalid `Some` fails before gap-filling

- **WHEN** one `Some` value is empty, relative-without-start, or a Windows ambient-dependent shape while other kinds would resolve cleanly
- **THEN** the typed refusal returns before any environment capture, gap discovery, or platform work runs for any kind.

#### Scenario: Missing kinds never consult ambient state

- **WHEN** a `None` kind resolves under the default chain with no start directory supplied and none of its declared variables is set
- **THEN** the platform tier supplies the result; the process working directory is never read. (Assigned chains that omit the platform entry reach terminus instead.)

#### Scenario: Family invalid arguments beat a reached malformed env value

- **WHEN** a registered discoverer's argument bag is invalid and a gap kind's reached declared variable is malformed
- **THEN** the argument refusal returns (family phase order validates arguments before gap fills, unlike single-resolve reach ordering where the env refusal returns first)

#### Scenario: Earlier gap failure beats a later malformed env value

- **WHEN** an earlier gap kind fails during its chain execution (for example a discovery execution failure) while a later gap kind's declared variable is malformed
- **THEN** the earlier gap's refusal returns and the later malformed value is never reached or validated

#### Scenario: Argument validation runs when environment wins

- **WHEN** a registered discoverer's argument bag is invalid and a gap kind's declared variable holds a valid directory
- **THEN** the validator's typed refusal returns instead of the environment root. (Family phase order validates arguments unconditionally before gap fills.)

#### Scenario: Complete values are used literally

- **WHEN** a `Some` value names a base-shaped directory a caller might have wanted structure appended to
- **THEN** the library uses it literally (validating shape only) and never appends class segments or structure; bases needing composition go through `local_root` first.

#### Scenario: Earlier gap may discover before a later gap's reached invalid value

- **WHEN** an earlier gap kind's chain reaches discovery successfully while a later gap kind's declared variable is malformed and reached
- **THEN** a recording discoverer shows the earlier gap's discovery executed before the later gap's refusal, and no bundle is returned. (This supersedes the former cross-gap env-value barrier, under which the malformed value failed before any gap discovery.)

#### Scenario: All-filled input is a pure validator

- **WHEN** every kind is supplied complete and valid (even with declared variables holding values, valid or not)
- **THEN** the bundle returns with `ExplicitDirectory` provenance throughout, without capturing the environment or validating discoverer arguments.
