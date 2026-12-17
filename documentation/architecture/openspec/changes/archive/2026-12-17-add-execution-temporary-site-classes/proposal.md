## Why

Two gaps sit on the same seam. First, ephemeral locations have no class: consumers hand-roll per-user runtime/temp resolution (Cistella's creation lock and session-attributable state, relayed at operator request), even though the platform concepts are standardized — XDG's runtime directory (`XDG_RUNTIME_DIR`, per-user, lifetime-scoped, distinct from durable state) and the conventional temp directory (`TMPDIR`/`TEMP`, `/tmp`). Mashing both into `State` puts lock/lease state in the durable tree, which consumers rightly refuse. Second, every per-user platform tier lacks its site-wide counterpart: XDG system lists (`XDG_CONFIG_DIRS`, `XDG_DATA_DIRS`), FHS locations (`/etc/xdg`, `/usr/local/share`, `/var/lib`, `/var/cache`), macOS `/Library/...`, and Windows `ProgramData` are all currently unreachable, and `Temporary`'s natural fallback (`/tmp`) is a site location that fits neither existing provenance variant ('user' labels would misstate its origin). Landing the site tier generically — for every class, as one more chain entry — keeps `Temporary` free of special-case fallback logic and closes the long-standing site-directions sketch (ideas/5) at the provenance/entry level.

## What Changes

- Two new directory classes: `Execution` (per-user runtime directory, lifetime distinct from durable state) and `Temporary` (conventional temp directory). They are distinct under XDG and may alias on other platforms (`Execution` on macOS is the per-user `$TMPDIR`; on Windows `Execution` has no platform form and is unavailable at both platform tiers).
- Two new provenance values closing the site mirror of the user pair: `SysvarSiteDirectory` (site base influenced by a system environment variable) and `DefaultSiteDirectory` (computed site default). The provenance vocabulary grows by two (exhaustive-match break, changelogged).
- One new chain entry source, `EntrySource::SiteDirectory` (collapsing the site pair as `UserDirectory` collapses the user pair), appended last in the default chain after `UserDirectory`, each entry `Continue`. Omitting it removes all site fallbacks; tagging it `Fail` fails instead of reaching terminus. For classes/platforms with no site form the entry is absent and continues.
- Generalized site derivation for every class in both modes (hand-derived; the `directories` user provider has no site roots — the sole lookup-flavored input is the Windows OS known-folder lookup for `ProgramData`, distinct from that provider):
  - Linux live: `Configuration` from first valid absolute `XDG_CONFIG_DIRS` entry, else `/etc/xdg`; `Data` from first valid absolute `XDG_DATA_DIRS` entry, else `/usr/local/share`; `State` `/var/lib`; `Cache` `/var/cache`; `Temporary` from absolute `TMPDIR`, else `/tmp`; `Execution` no site form. Empty and relative list elements are skipped (empty components are ignored by this resolver, never taken to mean the ambient working directory; the XDG specification requires absolute paths and defines no empty-component rule); validated application name appended as at the user tier.
  - macOS: `/Library/Application Support` (Configuration/Data/State) and `/Library/Caches` (Cache) as `DefaultSiteDirectory`; `Temporary` site fallback `/tmp`; `Execution` no site form.
  - Windows: `ProgramData` base (Configuration/Data/State/Cache) for the site tier; `Temporary` site fallback `{SystemRoot}\Temp`; `Execution` no site form. Windows site bases are input-derived, never constants: a missing or invalid input (live known-folder lookup unavailable; supplied key absent, empty, or relative) leaves the site tier absent for that class — no constant is invented.
  - Supplied mode: site sysvars derive from the snapshot only (`XDG_CONFIG_DIRS`/`XDG_DATA_DIRS`/`TMPDIR`/`ProgramData`/`SystemRoot` as applicable per platform); absent or invalid snapshot site sysvars fall to the platform-constant defaults where constants exist (Linux/macOS rows — constants are not live reads); Windows site rows are input-derived only, so absent/invalid snapshot keys leave the site tier absent. `Execution` remains unavailable in supplied mode wherever its user-tier snapshot keys are absent/invalid.
- User-tier additions: `Execution` derives from absolute `XDG_RUNTIME_DIR` (Linux) or `TMPDIR` (macOS) in both modes (live capture joins the existing one-shot platform snapshot; supplied mode reads the snapshot); `Temporary` user tier is `TMPDIR` on macOS and `TEMP`/`TMP` on Windows, with no Linux user-tier form (`TMPDIR` is the Linux site sysvar) — the chain entry, not class code, decides fallback order.
- Family bundles grow to six kinds: `PartialRoots` gains `temporary` and `execution`, `ResolvedRoots` likewise (struct-literal break for downstream constructors, changelogged). Family phases are otherwise unchanged; gaps fill through the assigned chain like every other kind.
- `distinct_directory_classes` applies uniformly at the site tier (class segment beneath the application directory on aliased platforms, no effect on Linux — unchanged policy).
- Default-chain consequence, recorded not hidden: classes whose user tier is unavailable (for example supplied mode with required keys absent, or `Temporary` without `TMPDIR`) now reach the site tier instead of the terminal error, except where no site form exists (`Execution` on Linux/Windows without its sysvar). The former "supplied empty environment yields Unavailable for every class" outcome narrows accordingly: `Execution` stays `Unavailable`; classes with site defaults resolve to site roots, while on Windows every site row is input-derived, so a supplied-empty environment still terminates `Unavailable` at the site tier too.

## Capabilities

### New Capabilities

- None. Site derivation lives in `platform-roots`, which already owns platform tiers and the provenance vocabulary; the reserved site-provenance names from ideas/5 are now adopted normatively.

### Modified Capabilities

- `platform-roots`: provenance vocabulary gains `SysvarSiteDirectory`/`DefaultSiteDirectory`; platform derivation gains the site tier for every class (live and supplied tables); documented precedence gains the terminal site entry.
- `resolution-chain`: `EntrySource` gains `SiteDirectory`; the default chain appends it after `UserDirectory`; site-tier production triggers discoverer-argument validation like user-tier production.
- `environment-input`: supplied-mode site derivation pins snapshot sysvars, list-element skipping, and constant defaults when snapshot sysvars are absent.
- `family-resolution`: bundles carry six kinds (`Temporary`, `Execution` added); the atomic-failure consequence when `Execution` cannot fill is documented with migration paths.
- `development-layout`: six directory classes and segments; `LocalStructure` grows override fields for the ephemeral classes.
- `supplied-resolution`: supplied-directory kind resolution extends to all six kinds.

## Impact

- `src/types.rs`: `DirectoryClass::{Temporary, Execution}`, `Provenance::{SysvarSiteDirectory, DefaultSiteDirectory}`, `EntrySource::SiteDirectory`, `Segment` mappings, `PartialRoots`/`ResolvedRoots` fields.
- `src/platform.rs`: live capture gains `XDG_RUNTIME_DIR` (and class-specific temp keys); site derivation tables per platform for live and supplied modes (including XDG list parsing over native bytes).
- `src/chain.rs`: `SiteDirectory` entry execution (platform-tier production with the argument-validation trigger); default chain append.
- `src/lib.rs` and `src/local.rs`: family gap iteration over six kinds; `LocalStructure` grows `temporary`/`execution` segment fields (downstream struct literals must add the fields or spread `..Default::default()`); `platform_root`/`platform_root_with_environment` pinned to user-then-site fallback for every class, with the resolver chain remaining the omission control.
- `tests/`: per-platform derivation matrix (cfg-gated expectations, cross-compiled where native execution is unavailable), supplied-mode site rules, chain site entry (omit/Fail/win-order), family six-kind bundle, list-element edge cases.
- Consumers: `Execution` unblocks Cistella's lock/runtime resolution without a `/tmp` invention in the library (their terminus policy stays theirs); exhaustive matches on `Provenance`/`EntrySource` and struct literals for `PartialRoots`/`ResolvedRoots` need new arms/fields.
