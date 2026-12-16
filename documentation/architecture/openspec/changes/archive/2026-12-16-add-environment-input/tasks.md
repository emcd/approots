## 1. Environment type

- [x] 1.1 Add public `Environment` (`String` names, `OsString` values) with `empty()`, `from_process()` (single `vars_os` enumeration at construction), consuming `with(name, value)` / `without(name)`, `Clone`/`PartialEq`, and a manual redacted `Debug` that never prints values.
- [x] 1.2 Add resolver builder slot `assign_environment(Environment)` (unset by default = live process reads), cloned with the resolver.

## 2. Platform tier under supplied environment

- [x] 2.1 Parameterize the platform capture so a supplied `Environment` replaces the live sweep and provider consultation: Linux XDG/home rules over snapshot values, macOS `HOME`-derived `Library/...` bases, Windows `APPDATA`/`LOCALAPPDATA` hand-derivation; missing or non-absolute required inputs yield `Unavailable` with no live or user-database fallback.
- [x] 2.2 Add `platform_root_with_environment(application, class, Option<&Environment>)`; `platform_root` keeps live-mode behavior byte-identical; provenance follows the existing Sysvar/Default rule over whichever input set produced the base.

## 3. Declared capture under supplied environment

- [x] 3.1 Route declared-variable capture through the assigned `Environment` when present (read-once per distinct name, unset/empty/non-UTF8 semantics unchanged); live mode keeps the `var_os` path byte-identical.

## 4. Contract tests

- [x] 4.1 Pin supplied-mode Linux platform derivation: absolute XDG override → `SysvarUserDirectory` from supplied bytes (including a non-UTF8 value), relative/empty XDG ignored to home default, hostile live values masked by snapshot absence, empty environment → `Unavailable`.
- [x] 4.2 Pin `from_process()` independence (post-construction live mutation invisible), `with`/`without` composition, and the Unix no-`HOME` divergence from live mode (snapshot `Unavailable` where live provider passwd fallback would succeed) behind the appropriate platform gates.
- [x] 4.3 Pin declared capture from supplied values: exact/base supply with provenance, snapshot absence fallthrough despite live value, zero-length `EmptyPath`, shared-value family outcome (exact read-once counting verified by inspection of the single capture-cache path — integration tests cannot observe supplied-map reads — rather than claimed as a dynamic cache proof), and unchanged declaration refusals.
- [x] 4.4 Pin non-interference: supplied environment with leaked live `GIT_DIR` still scrubs discovery subprocess env (child-process hostile-env control); debug output of a from-process environment contains no values.
- [x] 4.5 Add target-specific injected-derivation unit tests (pure snapshot-to-base derivation under `cfg(windows)` / `cfg(target_os = "macos")`) distinguishing injected behavior from native provider execution; confirm live-mode suites unchanged (existing tests pass without modification) and cross-target compile checks cover the macOS/Windows snapshot derivations. Native Windows/macOS execution evidence, where CI provides it, is reported as native; cross-target compilation alone is never claimed as execution.

## 5. Verification

- [x] 5.1 Run `cargo nextest run --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `openspec validate --all --strict` green on the implementation tree.
