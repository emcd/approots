## 1. Vocabulary and types

- [ ] 1.1 Add `DirectoryClass::Temporary` and `DirectoryClass::Execution` with segment mappings (`temporary`, `execution`) alongside the existing four classes.
- [ ] 1.2 Add `Provenance::SysvarSiteDirectory` and `Provenance::DefaultSiteDirectory`; add `EntrySource::SiteDirectory`; update every exhaustive match over the three enums.
- [ ] 1.3 Grow `LocalStructure` with `temporary`/`execution` segment fields (defaults `temporary`/`execution`, same validated-relative-component grammar and refusal outcomes); downstream struct-literal migration is recorded in 5.1.

## 2. Platform derivation (live and supplied)

- [ ] 2.1 Extend the live one-shot platform capture with the keys the new derivations read (`XDG_RUNTIME_DIR`, `XDG_CONFIG_DIRS`, `XDG_DATA_DIRS`, `TMPDIR`, `TEMP`, `TMP`, `SystemRoot` as each platform needs), preserving capture-once and native-byte handling.
- [ ] 2.2 Implement ephemeral user-tier derivation: `Execution` from absolute `XDG_RUNTIME_DIR` (Linux) / `TMPDIR` (macOS), unavailable on Windows; `Temporary` from absolute `TMPDIR` (macOS) / `TEMP` then `TMP` (Windows), no Linux user-tier form. Empty reads absent; relative reads unavailable at that tier.
- [ ] 2.3 Implement site-tier derivation for every class per platform (Linux XDG system lists with empty/relative element skipping over native bytes, FHS defaults `/etc/xdg`, `/usr/local/share`, `/var/lib`, `/var/cache`, `/tmp`; macOS `/Library/...` and `/tmp`; Windows `ProgramData` and `{SystemRoot}\Temp`), with `SysvarSiteDirectory`/`DefaultSiteDirectory` provenance and literal application-name append; `Execution` has no site form anywhere.
- [ ] 2.4 Mirror 2.2–2.3 in supplied mode over snapshot values only (snapshot site sysvars govern; absent/invalid falls to the same platform-constant defaults; provider never consulted).

## 3. Chain and family integration

- [ ] 3.1 Execute `SiteDirectory` entries in the chain (site production with the discoverer-argument-validation trigger, absence = no site form or no site inputs) and append `SiteDirectory` (`Continue`) to the default chain after `UserDirectory`.
- [ ] 3.2 Add `temporary` and `execution` fields to `PartialRoots` and `ResolvedRoots`; extend family gap iteration to six kinds with phases, capture eligibility, all-filled short-circuit, and literal `Some` handling unchanged in kind-generic form.
- [ ] 3.3 Extend `distinct_directory_classes` class-segment application to site-tier production (unchanged policy: aliased platforms only, no Linux effect).

## 4. Tests

- [ ] 4.1 Pin the derivation matrix in child processes (live and supplied): ephemeral classes per platform (cfg-gated expectations), site sysvar and default cells for every class, XDG list parsing (first valid wins; empty/relative elements skipped, never cwd), supplied-empty semantics (site constants resolve; `Execution` unavailable), snapshot site sysvar authority over live values.
- [ ] 4.2 Pin chain behavior: default-chain site fallback for `Temporary` without `TMPDIR`; site entry omitted reaches terminus; `Fail`-tagged site entry names `SiteDirectory` in `MissingEntry`; site production triggers argument validation proven with an assigned `[SiteDirectory]` chain excluding `Discovery` (the default chain's earlier discovery validation would mask a missing site trigger); unreached site entry executes nothing.
- [ ] 4.3 Pin family behavior: six-kind bundle with ephemeral gaps filled per chain, all-six-filled pure-validator short-circuit, ephemeral `Some` values literal, malformed reached ephemeral env fails the bundle, and the atomic-failure/recovery pair (Windows `Execution` gap without start/env/terminus fails the bundle; supplying `PartialRoots.execution` recovers it).
- [ ] 4.4 Pin local composition for the ephemeral classes: default and overridden `temporary`/`execution` segments at discovery, supplied-base, and declared-base tiers (platform tiers never apply structure), plus `platform_root*` user-then-site fallback including the variable-derived Windows SystemRoot temp label.

## 5. Documentation and verification

- [ ] 5.1 Changelog breaking notes: new provenance/entry-source/class variants and stream breaks, bundle field additions, `LocalStructure` field additions (struct-literal migration), `platform_root*` user-then-site pin, Windows input-derived site outcomes (no constants), default-chain reach extension (supplied-empty narrowing).
- [ ] 5.2 README and rustdoc sweep: six classes, site tier position and provenance, `Execution` Windows absence, supplied-mode site constants.
- [ ] 5.3 Run `cargo nextest run --locked`, `cargo clippy --locked --all-targets -- -D warnings` (host and Windows target), cross-target checks, and `openspec validate --all --strict` green on the implementation tree.
