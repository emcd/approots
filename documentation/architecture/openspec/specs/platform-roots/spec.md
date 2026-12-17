# platform-roots

## Purpose

Platform-standard roots (XDG/macOS/Windows via a lower-level crate), the closed provenance vocabulary, layer-list mechanics (closed lists, fault-on-unreadable), and shared name sanitization.

## Requirements

### Requirement: Platform-standard roots with preserved provenance

The library SHALL resolve platform-standard roots through the `directories` provider (live mode) or through hand-derivation from a caller-supplied `Environment` (supplied mode), and SHALL report provenance honestly in both modes: `SysvarUserDirectory` only for a valid absolute system-environment override value — Linux XDG overrides for the durable classes, and for the ephemeral classes also `XDG_RUNTIME_DIR` (Linux `Execution`), `TMPDIR` (macOS), and `TEMP`/`TMP` (Windows `Temporary`) — and `DefaultUserDirectory` otherwise (computed per-user defaults, including the home-derived and provider split). In supplied mode the base and its provenance SHALL derive from the same supplied values (never one live read for the base and another for the label), and the provider SHALL NOT be consulted. Under a supplied environment, Linux SHALL apply the live XDG rules over snapshot values (present, non-empty, absolute `XDG_*_HOME` overrides; empty or relative values ignored in favor of the home-derived default); macOS SHALL derive from the supplied `HOME` (`Library/Application Support` for configuration/data/state, `Library/Caches` for cache); Windows SHALL derive configuration/data from supplied `APPDATA` and cache/state from supplied `LOCALAPPDATA`. Missing or non-absolute required inputs in supplied mode SHALL yield `Unavailable` at the user tier rather than any live-environment or user-database consultation (the site tier of the `Site-standard roots with preserved provenance` requirement may still supply a root). The library SHALL NOT mutate the process environment around a provider call in either mode. User-tier derivation for the ephemeral classes (`Execution`, `Temporary`) follows `Ephemeral directory classes` below in both modes.

#### Scenario: Supplied absolute XDG override reports Sysvar provenance

- **WHEN** a supplied environment sets `XDG_STATE_HOME` to an absolute path on Linux
- **THEN** the state root derives from that value with `SysvarUserDirectory` provenance, even if the live process sets a different `XDG_STATE_HOME`

#### Scenario: Supplied empty environment yields user-tier Unavailable, not live fallback

- **WHEN** resolution runs with `Environment::empty()` assigned
- **THEN** under the default chain with no earlier producing entry, the user tier returns `Unavailable` for every class instead of consulting the live environment or the user database; on Linux/macOS classes with constant site forms resolve at the site tier, on Windows every site row is input-derived so the site tier is absent too, and `Execution` remains `Unavailable` overall at terminus

#### Scenario: From-process divergence is confined to non-environment sources

- **WHEN** `HOME` is unset in the live process, no valid absolute XDG override covers the requested Linux class, and resolution runs under `Environment::from_process()` on Unix
- **THEN** the user tier reports `Unavailable` (the passwd fallback that live mode applies is not consulted under a supplied environment). With a valid XDG override for the class, or on macOS/Windows platform derivation from present values, parity with live mode holds exactly as scoped in the design; all values present in the process environment resolve identically to live mode

#### Scenario: Relative supplied home never propagates

- **WHEN** a supplied environment carries a relative `HOME` and no valid absolute XDG override
- **THEN** the user tier returns `Unavailable` instead of returning a relative root

#### Scenario: Platform root carries provenance

- **WHEN** a caller resolves the cache kind with no explicit, development, or declared-environment root eligible and a viable user tier
- **THEN** the library returns the platform cache root with `SysvarUserDirectory` or `DefaultUserDirectory` provenance from the single input set that produced the base (live sweep or supplied environment); with no viable user tier the site tier applies instead, under the site requirement below

### Requirement: Propagation-safe normalization

The library SHALL normalize propagated roots to absolute paths lexically without canonicalizing, SHALL read blank platform-provider environment values as absent, and SHALL reject explicit empty values. The blank-as-absent rule governs platform-provider inputs only; caller-declared environment variables follow the stricter env-overrides rule where only an unset variable reads as absent and a zero-length value is malformed.

#### Scenario: Stamped root survives child working directories

- **WHEN** a resolved root is propagated to a child with its own working directory
- **THEN** the root still addresses the same location because it was absolutized lexically and never rewritten through symlinks.

### Requirement: Public name sanitization

The library SHALL expose a standalone, explicitly lossy name-sanitization helper keeping alphanumeric characters plus `-` and `_` and replacing everything else with `-`, so consumers stop duplicating the rule. Resolution accepts validated names literally and SHALL NOT promise cross-call, cross-application, or physical namespace uniqueness: distinct raw names may sanitize to the same value, filesystem case-folding and normalization vary, and a one-name read-only resolution has no candidate set to detect collisions against.

#### Scenario: Shared rule across consumers

- **WHEN** two consumers sanitize the same raw application name
- **THEN** both produce identical output from the shared helper.

#### Scenario: No uniqueness promised across calls

- **WHEN** two separate calls resolve names that sanitize to the same value
- **THEN** each call resolves its own name literally and neither claims the resulting namespaces are distinct.

### Requirement: Closed layer lists with fault-on-unreadable

The library SHALL treat an explicitly supplied layer list as closed (it replaces the tier stack and never falls through to unsupplied roots) and SHALL report an unreadable layer as a fault rather than silently falling through to lower-precedence layers. A nonexistent explicit layer is retained as a candidate (absence is not a fault); "unreadable" means the root-level probe of that layer fails with an error other than not-found.

#### Scenario: Explicit list replaces defaults

- **WHEN** a caller supplies an explicit layer list that omits the platform default
- **THEN** resolution consults only the supplied layers and never the platform default.

#### Scenario: Unreadable layer does not fall through

- **WHEN** a supplied layer exists but cannot be read
- **THEN** the library returns a fault naming that layer instead of resolving from a lower-precedence layer.

### Requirement: Closed provenance vocabulary

The library SHALL report exactly one provenance value for every resolved root, drawn from this closed set: `ExplicitBase`, `ExplicitDirectory`, `Discovery`, `SysvarUserDirectory`, `DefaultUserDirectory`, `SysvarSiteDirectory`, `DefaultSiteDirectory`, `AppvarBase`, `AppvarDirectory`. The set is closed: implementations SHALL NOT rename, add, or split values beyond these nine. Values name the root's source and shape: `Explicit*` for caller-passed roots (a base for layout composition vs an exact directory), `Discovery` for layout derived from a discovered base, `Appvar*` for caller-declared environment variables (a base for layout composition vs an exact directory, paralleling the `Explicit*` pair), and directories split by scope (per-user vs site-wide) and origin within scope (environment-influenced `Sysvar*` vs computed default `Default*`). No value SHALL carry VCS-specific or topology-specific meaning in the generic framework.

#### Scenario: Every root carries a vocabulary value

- **WHEN** a caller resolves any root through any tier
- **THEN** the result carries exactly one of the nine enumerated provenance values.

#### Scenario: Argument and environment stay distinct

- **WHEN** a caller passes an explicit root while the declared variable for that class is also set
- **THEN** the explicit result carries `ExplicitDirectory` and an environment-sourced exact directory carries `AppvarDirectory`, never the same value for different sources.

### Requirement: Honest provider adapter

Established platform crates may provide no state root on macOS/Windows, may transform application names, and commonly return paths without environment-versus-default origin. In live mode the library SHALL capture provider inputs once and derive the root and its provenance from that single capture, SHALL NOT infer origin by path equality, and SHALL NOT label an opaque provider result `DefaultUserDirectory` when the provider may have overridden it via environment. In supplied mode the library SHALL NOT consult the provider at all: bases SHALL be hand-derived from the supplied environment per the platform rules above, and provenance SHALL follow the same `SysvarUserDirectory`/`DefaultUserDirectory` rule over supplied values.

#### Scenario: No double-read across modes

- **WHEN** the live environment changes between provider construction and provenance labeling (live mode) or between supply and resolution (supplied mode)
- **THEN** the returned root and its provenance still derive from one consistent input set, and the process environment is never mutated to force agreement

#### Scenario: Missing state root is typed, not fabricated

- **WHEN** the applicable input set offers no state base (no valid home/known-folder result in live mode, no required supplied keys in supplied mode) and no contract mapping covers that platform
- **THEN** the library returns the typed unavailable outcome (or the documented fallback), never an invented path, in either mode

### Requirement: Documented precedence

The library SHALL apply, by default, the precedence `caller-supplied explicit root → declared environment value → eligible development/supplied-directory root → user platform root → site platform root` and report which tier supplied each result. Without any declaration the chain is identical to the three-tier order plus the terminal site entry. A caller-assigned resolution chain (see `resolution-chain`) replaces this order; the default chain above is the precedence when none is assigned.

#### Scenario: Explicit root wins with caller provenance

- **WHEN** a caller provides an explicit root and development mode would also be eligible
- **THEN** the library returns the explicit root with `ExplicitDirectory` provenance.

#### Scenario: Declared environment beats repository discovery

- **WHEN** a declared variable holds a valid directory while a repository checkout is also discoverable
- **THEN** the library returns the environment value with `AppvarDirectory` (or `AppvarBase`-composed) provenance and never consults the checkout.

#### Scenario: Site root is the last platform resort

- **WHEN** no user-tier input resolves a class that has a site form (for example `Temporary` with no `TMPDIR` on Linux)
- **THEN** the site tier supplies the root with `SysvarSiteDirectory` or `DefaultSiteDirectory` provenance, after every per-user tier

### Requirement: State root resolves on Windows and macOS

In **live mode**, the library SHALL base the state root on the platform provider's local application-data base on Windows (`{FOLDERID_LocalAppData}` via the provider) and application-support base on macOS (`~/Library/Application Support`). In **supplied mode**, Windows state SHALL derive from supplied `LOCALAPPDATA` and macOS state from supplied `HOME` (`Library/Application Support`), per the platform rules above. In both modes and in the standard layout — the free `platform_root` function (live) or its supplied-environment variant, or a `Resolver` whose `distinct_directory_classes` option is unset — the validated application name is appended literally, as for every other class, so every `DirectoryClass` resolves on every supported platform where its inputs exist.

#### Scenario: State root on Windows

- **WHEN** a caller resolves the state class on Windows through the platform tier in the standard layout
- **THEN** the library returns an absolute path beneath the local application-data base (live mode) or the supplied `LOCALAPPDATA` base (supplied mode), ending in the validated application name, with `DefaultUserDirectory` provenance.

#### Scenario: State root on macOS

- **WHEN** a caller resolves the state class on macOS through the platform tier in the standard layout
- **THEN** the library returns an absolute path beneath the application-support base (live mode) or the supplied `HOME`-derived `Library/Application Support` base (supplied mode), ending in the validated application name, with `DefaultUserDirectory` provenance.

#### Scenario: Platform classes may share one physical root

- **WHEN** a caller resolves `State` and `Cache` on Windows, or `State`, `Configuration`, and `Data` on macOS, in the standard layout (live mode or supplied mode with the required keys present)
- **THEN** the aliased classes return the same physical root (base + application name), and the library makes no promise of per-kind physical isolation on the platform tier; consumers needing isolation supply distinct explicit roots or request distinct directory classes.

#### Scenario: Distinct directory classes on request

- **WHEN** a caller sets the resolver's `distinct_directory_classes` builder option and a resolution reaches the platform tier on Windows or macOS (live or supplied inputs)
- **THEN** the library appends the class's segment beneath the application directory (`<base>/<application>/<class>`), so every class addresses a distinct directory. Explicit-root and development-tier results are unchanged by the option, provenance is unchanged, and the free `platform_root` function (and its supplied-environment variant) always uses the standard layout. On Linux the option has no effect — leaving Linux unchanged is the chosen policy (distinct XDG overrides could otherwise produce aliased bases there too) — and the standard layout applies everywhere when the option is unset.

#### Scenario: Every class resolves on every supported platform

- **WHEN** a caller resolves each of the four classes on Linux, Windows, or macOS with resolvable inputs (a constructible provider configuration in live mode, or the required supplied keys present in supplied mode), in the standard layout
- **THEN** each class returns an absolute path ending in the validated application name (typed unavailable remains possible only when the applicable inputs cannot be constructed, for example when no home/provider result exists live or required supplied keys are absent).

### Requirement: Site-standard roots with preserved provenance

The library SHALL derive site-wide platform roots hand-crafted per platform, with provenance `SysvarSiteDirectory` when a system environment variable influenced the base and `DefaultSiteDirectory` for computed platform constants or live known-folder defaults. The `directories` user provider SHALL NOT be consulted for site roots in either mode; the sole lookup-flavored input is the Windows OS known-folder lookup for `ProgramData` (live mode), which is distinct from the `directories` user provider, and its unavailability SHALL leave the Windows site rows absent (never a forwarded provider error). The validated application name SHALL be appended literally, as at the user tier. In live mode, inputs SHALL come from the same one-shot capture as user-tier inputs; in supplied mode, site sysvars SHALL derive from the supplied environment only, and absent or invalid snapshot site sysvars SHALL fall to the platform-constant defaults where constants exist (Linux/macOS rows; constants are not live reads). Windows site rows have no constants: a missing or invalid input (live known-folder lookup unavailable, or supplied key absent, empty, or relative) SHALL leave the site tier absent for that class, and no constant SHALL be invented. Linux site derivation SHALL be: Configuration from the first valid absolute entry of `XDG_CONFIG_DIRS` (default `/etc/xdg`), Data from the first valid absolute entry of `XDG_DATA_DIRS` (default `/usr/local/share`), State `/var/lib`, Cache `/var/cache`, Temporary from an absolute `TMPDIR` else `/tmp`, Execution no site form. List parsing SHALL split on the platform separator over native bytes and SHALL skip empty and relative elements (empty components are ignored by this resolver, never taken to mean the ambient working directory; the XDG specification requires absolute paths and defines no empty-component rule); no valid entry behaves as unset. macOS site derivation SHALL be `/Library/Application Support` for Configuration/Data/State, `/Library/Caches` for Cache (both `DefaultSiteDirectory`), `/tmp` for Temporary, and no site form for Execution. Windows site derivation SHALL base Configuration/Data/State/Cache on the `ProgramData` location — the live known-folder base with `DefaultSiteDirectory` provenance, or an absolute supplied `ProgramData` key with `SysvarSiteDirectory` provenance in supplied mode — and Temporary on `{SystemRoot}\Temp` derived from a valid captured (live) or snapshot (supplied) `SystemRoot` with `SysvarSiteDirectory` provenance in both modes (variable-derived results SHALL NOT also be labeled default). Missing or invalid `ProgramData`/`SystemRoot` inputs leave the respective site rows absent. Execution has no site form. The free `platform_root` and `platform_root_with_environment` functions SHALL resolve the user tier then the site tier for every class under this requirement and the user-tier requirement above, so a variable-derived Windows SystemRoot temp from a free function carries `SysvarSiteDirectory`. The `distinct_directory_classes` option SHALL apply at the site tier exactly as at the user tier (class segment appended on aliased platforms, no effect on Linux).

#### Scenario: XDG system list supplies the configuration site root

- **WHEN** live `XDG_CONFIG_DIRS` is `/opt/company:/etc/xdg` on Linux and no user-tier input resolves Configuration
- **THEN** the site tier returns `/opt/company/<app>` with `SysvarSiteDirectory` provenance

#### Scenario: Empty and relative list elements never mean cwd

- **WHEN** `XDG_DATA_DIRS` is `:relative:/usr/share:` on Linux
- **THEN** the site tier returns `/usr/share/<app>`; no element is resolved against the ambient working directory

#### Scenario: Site defaults need no inputs

- **WHEN** resolution runs with `Environment::empty()` assigned on Linux for the State class and the chain reaches the site entry
- **THEN** the site tier returns `/var/lib/<app>` with `DefaultSiteDirectory` provenance from the platform constant alone

#### Scenario: Execution has no site form

- **WHEN** the chain reaches the site entry for `Execution` on any platform
- **THEN** the site entry is absent (no site location is invented); under the default chain (`SiteDirectory` Continue, absent terminus) resolution reaches terminus `Unavailable`, and under a `Fail`-tagged site entry it returns `MissingEntry` naming `SiteDirectory`, per the chain absence rules

### Requirement: Ephemeral directory classes

The library SHALL provide `Temporary` and `Execution` as directory classes distinct from the durable classes, deriving their user-tier roots per platform in both modes from the same captured input set as the other classes (live sweep or supplied environment; supplied absent/invalid keys yield user-tier `Unavailable`, never a live read). `Execution` SHALL derive from an absolute non-empty `XDG_RUNTIME_DIR` on Linux and an absolute `TMPDIR` on macOS, and SHALL have no Windows form (unavailable at both platform tiers). `Temporary` SHALL derive from an absolute `TMPDIR` on macOS and from absolute `TEMP` then `TMP` on Windows, and SHALL have no Linux user-tier form (`TMPDIR` is the Linux site sysvar, derived at the site tier). Empty values read as absent; relative values read as unavailable at that tier, never joined against any base or the ambient working directory. The validated application name SHALL be appended literally. Derivation is path computation only: ownership, permission, and lifetime verification of any derived runtime/temp location remain the caller's, and the library SHALL NOT inspect them.

#### Scenario: Runtime directory on Linux

- **WHEN** a caller resolves `Execution` on Linux with `XDG_RUNTIME_DIR` set to an absolute path
- **THEN** the library returns `<xdg-runtime-dir>/<app>` with `SysvarUserDirectory` provenance

#### Scenario: Relative runtime directory is unavailable, not cwd-relative

- **WHEN** `XDG_RUNTIME_DIR` is relative or empty (live capture or supplied snapshot)
- **THEN** the user tier is unavailable for `Execution` and no site form exists, so resolution reaches terminus without consulting the ambient working directory

#### Scenario: Temporary falls through to the site tier on Linux

- **WHEN** a caller resolves `Temporary` on Linux with no valid `TMPDIR`
- **THEN** the user tier is absent and the site tier returns `/tmp/<app>` with `DefaultSiteDirectory` provenance

#### Scenario: Windows execution is unavailable, temporary is not

- **WHEN** a caller resolves `Execution` and `Temporary` on Windows with `TEMP` set absolute
- **THEN** `Temporary` returns `<temp>/<app>` with `SysvarUserDirectory` provenance while `Execution` is unavailable at both platform tiers
