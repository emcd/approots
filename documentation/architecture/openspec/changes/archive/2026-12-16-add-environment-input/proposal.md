## Why

Resolution reads the live process environment in the platform tier and in declared-environment capture, so callers who need deterministic, testable inputs (Cistella's `HostEnv` seam is the motivating consumer, 28 call sites) must hand-roll their own XDG/HOME logic and keep it forever — the exact legacy duplication this crate exists to absorb. A caller-supplied environment input lets resolution parameters replace live process values authoritatively, so consumers can delete hand-rolled environment handling while keeping hermetic tests. The input is named `Environment` (`approots::Environment`): `None` means the process environment (today's behavior), a supplied value is authoritative and never silently merged with live values, and merge/tweak outcomes are constructed explicitly by the caller (`from_process().with(...).without(...)`).

## What Changes

- New public `Environment` type: an explicit name-to-value environment representation preserving unset versus empty versus non-UTF8 distinctions (`OsString` values). Constructors: `empty()` (starts with nothing set), `from_process()` (copies the process environment at construction time). Modifiers: `with(name, value)` and `without(name)`, each consuming and returning the value so outcomes compose as data.
- Resolver builder slot `assign_environment(Environment)` (unset by default, meaning live process reads) and free-function input `platform_root_with_environment(application, class, Option<&Environment>)`, where `None` selects the process environment and `Some` selects the supplied value authoritatively.
- A supplied `Environment` governs exactly two input families: platform-tier derivation (XDG variables and home inputs, with provenance derived from the same supplied values) and declared-environment capture (declared variable values read from the supplied map instead of `var_os`). It never alters subprocess environments: Git discovery still scrubs `GIT_*` from the child environment, and discovery has no snapshot input.
- No snapshot merging, no process-environment mutation, no user-database (`getpwuid`) consultation under a supplied environment: constituents are the map contents only, with exact-case `String` name matching on every platform (a deliberate divergence from live Windows case-insensitive lookup; non-UTF8 names are skipped by `from_process()`). `from_process()` parity with live mode is therefore bounded and stated precisely in the design (Unix passwd fallback; Windows known-folder divergence) — determinism, not parity, is the guarantee.
- Per-platform derivation under a supplied environment: Linux hand-derives from snapshot `XDG_*_HOME`/`HOME` (valid absolute XDG wins as `SysvarUserDirectory`, otherwise the home-derived default; relative or empty XDG values are ignored exactly as in live mode); macOS hand-derives from snapshot `HOME` (`Library/Application Support`, `Library/Caches`, state falling back to data); Windows hand-derives config/data from `APPDATA` and cache/state from `LOCALAPPDATA`, accepting divergence from known-folder results whenever the supplied values differ from them (from-process copies included). Missing or non-absolute required inputs under a supplied environment yield `Unavailable`, never a live read.
- Provenance vocabulary is unchanged (closed at seven). No new dependencies. Additive: without an assigned environment, resolved paths and provenance are byte-identical to 0.4.1.

## Capabilities

### New Capabilities

- `environment-input`: caller-supplied authoritative environment values for resolution inputs, with construction semantics (`empty`/`from_process`/`with`/`without`), unset/empty/non-UTF8 preservation, redacted debug output, and non-interference with subprocess environments.

### Modified Capabilities

- `platform-roots`: platform derivation consumes the assigned `Environment` when supplied, deriving base and `SysvarUserDirectory`/`DefaultUserDirectory` provenance from the same supplied values; per-platform snapshot derivation rules and the no-user-database rule are pinned.
- `env-overrides`: declared-variable capture reads from the assigned `Environment` when supplied, preserving read-once-per-name, empty-is-malformed, and native-byte semantics.

## Impact

- `src/lib.rs`: `Environment` type and builder slot; declared-env capture reads the assigned environment when present.
- `src/platform.rs`: snapshot derivation parameterized by the assigned environment, including macOS/Windows hand-derived bases under a supplied environment.
- `src/types.rs`: no provenance or error changes expected.
- `tests/`: snapshot-mode contract tests (platform provenance from supplied values, authoritative replacement of hostile live values, empty-environment unavailability, derived-copy tweaks, non-UTF8 preservation) run without mutating the test runner's process environment; live-mode suites must remain byte-identical.
- Consumers: Cistella can delete its hand-rolled XDG/HOME helpers and keep its snapshot-shaped tests; other consumers are unaffected unless they assign an environment.
