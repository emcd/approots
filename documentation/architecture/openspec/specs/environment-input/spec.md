# environment-input

## Purpose

Caller-supplied authoritative environment values for resolution inputs, with construction semantics (`empty`/`from_process`/`with`/`without`), unset/empty/non-UTF8 preservation, redacted debug output, and non-interference with subprocess environments.

## Requirements

### Requirement: Caller-supplied environment input

The library SHALL provide an `Environment` input type holding explicit name-to-value environment representations for resolution. The type SHALL expose `empty()` (no variable set), `from_process()` (a copy of the process environment captured at construction), `with(name, value)`, and `without(name)`; `with`/`without` SHALL consume and return the environment so derived copies compose as data. Values SHALL preserve native bytes: non-UTF8 values SHALL round-trip byte-identically, and unset (absent name), empty (zero-length value), and set states SHALL remain distinguishable. Debug output SHALL NOT print values.

#### Scenario: Empty environment reads every variable as unset

- **WHEN** resolution runs with `Environment::empty()` assigned
- **THEN** every environment lookup (platform inputs and declared variables) reads as unset, regardless of the live process environment

#### Scenario: From-process copy is independent after construction

- **WHEN** a resolution-relevant variable changes in the live process after `Environment::from_process()` runs
- **THEN** resolution against that copy observes the value captured at construction, not the later live value

#### Scenario: Explicit tweaks compose without live reads

- **WHEN** a caller passes `Environment::from_process().with("XDG_STATE_HOME", "/alt/state").without("HOME")`
- **THEN** resolution observes `/alt/state` for `XDG_STATE_HOME` and unset for `HOME`, with no other live-process consultation for supplied inputs

#### Scenario: Non-UTF8 snapshot values survive byte-identically

- **WHEN** a supplied environment carries a non-UTF8 absolute `XDG_STATE_HOME` value
- **THEN** the selected platform base preserves those bytes exactly and reports `SysvarUserDirectory`

### Requirement: Authoritative supply replaces live reads

When an `Environment` is supplied (resolver builder slot assigned, or the `Option<&Environment>` free-function input is `Some`), it SHALL be authoritative for every resolution input it governs — user-tier platform derivation, site-tier platform derivation, ephemeral-class derivation, and declared-variable capture: a name absent from the supplied environment SHALL read as unset even when the live process sets it, and the library SHALL NOT merge supplied and live values or mutate the process environment. Site sysvars (`XDG_CONFIG_DIRS`, `XDG_DATA_DIRS`, `TMPDIR`, `ProgramData`, `SystemRoot` as applicable) SHALL derive from the snapshot only; when a snapshot site sysvar is absent or yields no valid entry, the platform-constant site default SHALL apply where a constant exists (Linux/macOS rows; constants are not live reads and do not break supply authority). Windows site rows are input-derived only: absent, empty, or relative snapshot `ProgramData`/`SystemRoot` keys leave the site tier absent, and no constant SHALL be invented. When no environment is supplied, resolution SHALL read the live process environment exactly as before this capability existed.

#### Scenario: Supplied value overrides hostile live value

- **WHEN** the live process sets `XDG_CONFIG_HOME` to `/live` and resolution runs with a supplied environment setting it to `/supplied`
- **THEN** the platform configuration base is `/supplied`, derived solely from the supplied value

#### Scenario: Absence in supplied environment masks live value

- **WHEN** the live process sets `XDG_CACHE_HOME` but the supplied environment omits it
- **THEN** the cache base derives from the supplied environment's home input (or is unavailable at the user tier), never from the live `XDG_CACHE_HOME`

#### Scenario: Live mode unchanged without supply

- **WHEN** no environment is assigned
- **THEN** platform roots and declared-variable reads behave byte-identically to the pre-capability library, including live capture-once semantics

#### Scenario: Supplied Windows derivation may diverge from known folders

- **WHEN** resolution runs under a supplied environment on Windows whose `APPDATA` differs from the known-folder roaming path (including a `from_process()` copy after the OS redirects the profile)
- **THEN** configuration/data derive from the supplied `APPDATA` value, not the known folder; parity with live mode is not claimed

#### Scenario: Exact-case name matching in supplied mode

- **WHEN** a supplied environment carries `appdata` (lowercase) on Windows, or a declared-variable key differing only in case from the declared name
- **THEN** lookups for `APPDATA` / the declared name read as unset (supplied matching is exact-case on every platform, unlike live Windows lookup)

#### Scenario: Non-UTF8 variable names are skipped by from_process

- **WHEN** the process environment contains a variable whose name is not valid UTF-8 (reachable on Unix)
- **THEN** `Environment::from_process()` omits that entry; values with non-UTF8 bytes under valid names are preserved normally

#### Scenario: Supplied site sysvar governs the site tier

- **WHEN** the live process sets `XDG_CONFIG_DIRS` to `/live-sys` and a supplied environment sets it to `/supplied-sys:/etc/xdg`, and resolution reaches the site entry for Configuration
- **THEN** the site base is `/supplied-sys`, derived solely from the supplied value, with `SysvarSiteDirectory` provenance

#### Scenario: Absent supplied site sysvar falls to the constant default

- **WHEN** a supplied environment omits `XDG_CONFIG_DIRS` entirely (live process sets it) and resolution reaches the site entry for Configuration on Linux
- **THEN** the site base is the `/etc/xdg` constant with `DefaultSiteDirectory` provenance, never the live list

#### Scenario: Absent supplied Windows site keys leave the site tier absent

- **WHEN** resolution runs under the default chain with a supplied environment on Windows omitting `ProgramData` and `SystemRoot` (live process sets both), no earlier entry produces a root, and the chain reaches the site entry
- **THEN** the site tier is absent for every class (Windows site bases are input-derived; no constant is invented) and resolution reaches the absent terminus with `Unavailable` (a `Fail`-tagged site entry would instead return `MissingEntry` naming `SiteDirectory`)

### Requirement: Supplied environment is a resolution-input model only

A supplied `Environment` SHALL govern only resolution inputs (platform derivation and declared-variable capture). It SHALL NOT feed, filter, or restore subprocess environments: Git discovery SHALL continue to construct child environments from the live process exactly per the `git-discovery` subprocess policy in force, whether or not an environment is supplied; values carried in a supplied environment SHALL NOT feed subprocess construction.

#### Scenario: Discovery hardening unaffected by supplied environment

- **WHEN** resolution runs with a supplied environment while the live process carries a leaked `GIT_DIR`
- **THEN** Git discovery still scrubs `GIT_DIR` from the child environment and binds the checkout of the explicit origin directory
