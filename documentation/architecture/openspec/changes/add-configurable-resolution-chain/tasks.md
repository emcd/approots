## 1. Chain types and builder state

- [ ] 1.1 Add `ResolverEntry { source, absence }`, `EntrySource` (`ExplicitDirectory`, `AppvarDirectory`, `AppvarBase`, `Discovery`, `UserDirectory`), `AbsenceAction::{Continue, Fail}`, `Terminus::{Absent, Present(ResolvedRoot)}`, and `ResolutionError::MissingEntry { source }` carrying the failing entry source.
- [ ] 1.2 Add builder assignments `assign_resolver_entries(Vec<ResolverEntry>)` and `assign_terminus(Terminus)` with the default chain (today's precedence, all `Continue`) and default `Terminus::Absent` when never assigned.

## 2. Chain execution

- [ ] 2.1 Execute the assigned chain sequentially in `resolve`: per-source absence definitions, `Fail` → `MissingEntry`, invalid candidates erroring at reach, winner provenance unchanged; exhaustion → terminus (`Present` returns the supplied root, `Absent` returns `Unavailable(class)`).
- [ ] 2.2 Keep capture discipline: declared values captured once per resolve before execution; validation moves to entry reach (unreached env values never validate); declaration checks stay capture-time.
- [ ] 2.3 Run family gap filling through the assigned chain per gap kind with the phase order of decision 4 (Some validation → capture/declaration checks → argument validation → per-gap chain runs; all-filled short-circuit unchanged).

## 3. Scope pull from the generic interface

- [ ] 3.1 Make `Scope` crate-private; remove the generic crate-root re-export; audit public signatures (`Scope`/`Scope::parse` only removals) and add a compile-level guard test or doc assertion that the generic surface names no Git topology (existing `SCOPE_*` consts and the `scope` argument remain the selection mechanism); record the migration (constants + `discoverer_argument`) and the `MissingEntry`-variant exhaustive-match break in the changelog.

## 4. Contract tests

- [ ] 4.1 Pin default-chain identity: unassigned resolver matches 0.4.1 behavior across explicit/env/discovery/platform winners, including explicit masking and capture-once sharing.
- [ ] 4.2 Pin assigned-order wins (discovery before platform; platform before discovery) and explicit-entry omission ignoring the explicit argument.
- [ ] 4.3 Pin absence actions per source: `Fail` on absent explicit/env/discovery/platform produces `MissingEntry` naming the source; `Continue` falls through; invalid reached candidates error under both actions.
- [ ] 4.4 Pin terminus: `Present` returns the supplied root after full continuation (including empty chain), `Absent` preserves `Unavailable`, and terminus is not accepted as a chain entry source.
- [ ] 4.5 Pin reach discipline with a recording discoverer (zero invocations when an earlier entry wins; argument validation still precedes a reached discovery entry) and sequential env validation (valid exact masks malformed unreached base; reached malformed exact/base errors; cross-class reached malformed still errors).
- [ ] 4.7 Pin capture/ordering determinism: omitted-explicit chains ignore the argument; no-appvar chains never capture (silent invalid declarations); late explicit loses to declaration errors but wins over unreached invalid values; malformed reached env beats invalid arguments; valid env winner loses to invalid arguments; recorder shows an earlier family gap discovering before a later gap's reached refusal; family invalid arguments beat a reached malformed gap env value while single-resolve ordering returns the env refusal first; an earlier gap's execution failure beats a later gap's malformed value (never validated). Update the two superseded 0.4.1 barrier tests by name (`invalid_unused_shape_still_refuses`, `family_malformed_unused_shape_errors_at_barrier` / `environment_barrier_runs_before_any_discovery`) to the superseded semantics.
- [ ] 4.8 Pin terminus validation: `Present` with relative/empty root refuses at reach and never returns it; valid supplied root returns byte-identically with caller provenance.
- [ ] 4.6 Pin family gaps under an assigned chain (Fail entry fails the bundle, Present terminus fills gaps, Some phases and all-filled short-circuit unchanged).

## 5. Verification

- [ ] 5.1 Run `cargo nextest run --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `openspec validate --all --strict` green on the implementation tree.
