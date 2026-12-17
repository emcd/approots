## MODIFIED Requirements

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
