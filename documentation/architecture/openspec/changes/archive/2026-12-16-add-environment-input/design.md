# Design: caller-supplied Environment input

## Context

Two resolution input families read the live process environment today: the platform tier (the internal capture-once `PlatformSnapshot` in `src/platform.rs`, deriving base and provenance from one `var_os` sweep plus the provider's home) and declared-environment capture in `src/lib.rs` (one `var_os` read per distinct declared name per capture). A consumer needing deterministic inputs (Cistella's `HostEnv` seam) must replicate the platform logic itself. This change externalizes the snapshot: callers may supply the environment values resolution consumes, constructed explicitly as data.

## Decisions

### 1. The type is `Environment`, and supply is all-or-nothing

`approots::Environment` wraps an ordered name-to-value map (`String` names, `OsString` values). It preserves the three states the library already distinguishes: unset (name absent), empty (zero-length value), and non-UTF8 (native bytes preserved end to end, never lossy-converted). Supply semantics, settled with the motivating consumer:

- No environment assigned (`None` at the free function, builder slot never called): resolution reads the live process environment exactly as 0.4.1.
- `Environment::empty()`: nothing is set; every lookup reads as unset.
- `Environment::from_process()`: enumerates `std::env::vars_os` once at construction; the copy is thereafter independent of the live environment.
- A supplied environment is authoritative: a name absent from it reads as unset even if the live process sets it. There is no merging and no fallback read. Callers wanting derived copies construct them explicitly with `.with(name, value)` / `.without(name)`.

`Debug` is implemented manually to redact values (names may print; values never do): a from-process copy inevitably contains credentials, and logging a resolver must not leak them. `Clone` and `PartialEq` derive normally.

Name domain: keys are `String` names matched **exactly, case-sensitively, on every platform** — supplied mode performs no case folding. This intentionally diverges from live Windows lookup, where `var_os` is case-insensitive: a supplied key `appdata` does not satisfy a lookup for `APPDATA`, and a declared `MYAPP_X` does not read a supplied `myapp_x`. `from_process()` copies names as `std::env::vars_os` enumerates them; entries whose *names* are not valid UTF-8 (possible on Unix) cannot be represented as `String` keys and are skipped — declared names are `String` too, so skipped entries are unreachable by construction. Values are never skipped for encoding reasons.

### 2. Attachment points: builder slot and one free-function variant

`Resolver::assign_environment(Environment)` stores the value on the resolver (cloned with it); the free function gains `platform_root_with_environment(application, class, Option<&Environment>)`. `platform_root` remains as the live-mode spelling. We deliberately do not add per-call snapshot parameters to `resolve`/`resolve_partially_explicit`: the resolver is the configured unit in this crate (discoverers, declarations, and structure all attach there), and per-call variation remains available by cloning a configured resolver.

### 3. What the supplied environment governs — and what it never touches

Governed: (a) platform-tier derivation inputs (`XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `HOME`, and on Windows `APPDATA`/`LOCALAPPDATA` — no other Windows keys are consulted); (b) declared-variable capture (each declared name reads from the map; read-once-per-name caching, empty-is-`EmptyPath`, and native preservation carry over unchanged).

Never governed: subprocess environments. Git discovery scrubs `GIT_*` from the child process environment by reading the live process (the blast site, exactly as specified by the `git-discovery` capability in force), and a supplied `Environment` does not feed, filter, or restore subprocess variables. The snapshot is a resolution-input model, not a process-environment model; conflating them would silently change discovery hardening.

### 4. Per-platform derivation under a supplied environment

Live mode is untouched. Under a supplied environment, derivation is hand-derived from map contents only — the `directories` provider is not consulted, because it reads live state (known folders on Windows, `$HOME` plus `getpwuid` fallback on Unix) and cannot accept injected inputs:

- **Linux:** identical rules to live mode over snapshot values: a present, non-empty, absolute `XDG_*_HOME` is the override (`SysvarUserDirectory`); otherwise the default derives from snapshot `HOME` (`DefaultUserDirectory`). Empty or relative XDG values are ignored (not refused), matching live behavior. Missing/relative `HOME` with no valid XDG override yields `Unavailable`.
- **macOS:** snapshot `HOME` hand-derives `Library/Application Support` (configuration, data, and state — the provider has no state directory there, so state falls back to data as today) and `Library/Caches`. Missing/relative `HOME` yields `Unavailable`. Provenance is `DefaultUserDirectory`, as live.
- **Windows:** snapshot `APPDATA` hand-derives configuration and data (roaming), snapshot `LOCALAPPDATA` hand-derives cache and state (the state fallback). Missing required values yield `Unavailable`. This can diverge from the known-folder result when environment values diverge from the OS-known folders (domain redirection) — **including for `Environment::from_process()` copies**, because live mode reads known folders, not these variables. Windows snapshot parity with live mode is therefore guaranteed only when the supplied `APPDATA`/`LOCALAPPDATA` happen to equal the known folders; supplied Windows derivation is a defined model of its own, not a copy of provider behavior.
- **No user database:** under a supplied environment, nothing consults `getpwuid` or known-folder APIs. Consequently `from_process()` parity with live mode is precise but bounded: on Linux it differs exactly when the provider would consult beyond the process-environment map **and no valid XDG override covers the requested class** (Unix `HOME` unset/empty with no valid absolute `XDG_*_HOME` for the class → passwd fallback live, `Unavailable` supplied; with a valid XDG override the home is never consulted and parity holds); on macOS it differs in that same unset-`HOME` case; on Windows *platform derivation* may differ whenever known folders and `APPDATA`/`LOCALAPPDATA` differ, from-process copies included (declared-variable lookup remains exact-case supplied vs case-insensitive live regardless of any known-folder equality). Parity statements in the specs are scoped accordingly; tests pin each divergence rather than claiming blanket equivalence.

### 5. Provenance honesty preserved

`SysvarUserDirectory` is reported only for a valid absolute Linux XDG override, whether the value came from the live sweep or the supplied map — the *source of the input* does not change the provenance rule, and no value is labeled from a different read than the one that produced the path. The closed seven-value vocabulary is unchanged; `Environment` introduces no provenance.

## Risks / Trade-offs

- **Snapshot-mode platform divergence (Windows/macOS):** hand-derived bases can differ from provider results under redirected profiles or missing-`HOME` passwd setups. Mitigation: documented per-platform rules, absolute-value enforcement (`Unavailable` over relative propagation, as today), and cross-target compile checks; native Windows/macOS execution remains unexecuted and is reported as such.
- **Stale copies:** `from_process()` freezes values at construction. That is the semantics callers opt into for determinism; live mode remains the default for callers who want current values.
- **Secret-bearing copies:** a from-process environment holds credentials. Mitigated by redacted `Debug` (values never print) and by the type being an explicit caller construction.
- **Scope creep toward a general env model:** the type is deliberately minimal (construct, tweak, supply). No iteration-time live reads, no merging helpers beyond `with`/`without`, no subprocess coupling.
