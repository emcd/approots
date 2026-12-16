## Why

The fixed precedence chain (explicit → declared env → discovery → platform) cannot express consumer policies the library's own consumers already encode by hand: Cistella's supplied configuration tier is closed (a missing supplied root must fail, not fall through to the platform), and several consumers need platform-before-discovery or discovery-must-succeed orderings. Baking each variation into caller glue re-creates the drift this crate exists to absorb. A builder-assigned, data-driven resolution chain — entries with per-entry absence actions, terminated implicitly — makes order and absence policy library behavior while keeping today's chain as the default (with only the enumerated sequential-evaluation deltas).

## What Changes

- New builder assignment `assign_resolver_entries(Vec<ResolverEntry>)` replaces the resolver's chain (default: today's precedence, all entries `Continue`). `ResolverEntry` is data: an `EntrySource` plus an `AbsenceAction::{Continue, Fail}`. `EntrySource` mirrors `Provenance` names for selectable sources — `ExplicitDirectory` (the per-call explicit argument), `AppvarDirectory`, `AppvarBase`, `Discovery`, and `UserDirectory` (collapsing `SysvarUserDirectory`/`DefaultUserDirectory`, whose split the environment input decides, not the caller; a future `SiteDirectory` pairs with it). `Discovery` carries no scope payload: local/common selection stays a `VcsDiscovererGit` discoverer argument, and `Scope` is pulled out of the generic framework interface by making it crate-private (no generic-framework use exists; migration in the design).
- Absence policies govern only absence: `ExplicitDirectory` absent = no explicit argument; `Appvar*` absent = undeclared for the class or unset; `Discovery` absent = genuine absence; `UserDirectory` absent = `Unavailable`. `Fail` stops the chain with a new typed `MissingEntry` error carrying the failing `EntrySource`. Present-but-invalid candidates always error when reached, regardless of policy or position. Winning roots keep their existing `Provenance`; the vocabulary stays closed at seven.
- New builder assignment `assign_terminus(Terminus)`; `Terminus` is implicit at chain end and never a chain entry. `Terminus::Absent` (default) preserves today's exhaustion behavior (platform-only exhaustion returns `Unavailable(class)`); `Terminus::Present(ResolvedRoot)` returns the caller-supplied root when every entry continued. The supplied root's path is shape-validated (absolute, non-empty, Windows ambient-independent) when the terminus is reached — an invalid supplied root is a typed refusal, never returned — while its provenance is caller-chosen trusted input, returned as supplied; the library cannot verify provenance truth for a caller-fabricated root.
- Environment evaluation becomes sequential under the chain: a reached env entry validates its captured value; an entry shadowed by an earlier winner never validates (superseding the 0.4.1 both-shapes barrier, consistent with the existing explicit-masks-environment precedent). Declaration errors (`InvalidEnvDeclaration`, `DuplicateEnvDeclaration`) remain capture-time refusals — they are builder-configuration errors, not environment values.
- No `resolve_with_chain` variants: `resolve` and `resolve_partially_explicit` (family gaps) execute the assigned chain; `resolve`'s explicit argument is consulted only through the `ExplicitDirectory` entry. Dependency-free. An unassigned chain preserves 0.4.1 outcomes except the deliberate sequential-evaluation deltas specified in the design (unreached-invalid env masking; error-variant change when a malformed env value and invalid discoverer arguments coincide) — those cases are enumerated, not covered by a blanket byte-identical claim. Two source breaks are called out for migration: the new `MissingEntry` error variant (downstream exhaustive matches on `ResolutionError` gain an arm — compiler-surfaced) and the `Scope` export removal below.

## Capabilities

### New Capabilities

- `resolution-chain`: builder-assigned entry lists with per-entry absence actions, source/provenance mirroring, implicit terminus, sequential reach-validation, and typed missing-entry failure.

### Modified Capabilities

- `env-overrides`: value validation moves from validate-both-first to validate-when-reached; the both-shapes barrier is superseded by winner-masks-loser (declaration checks unchanged).
- `supplied-resolution`: the documented precedence becomes the default chain; the explicit argument participates via the `ExplicitDirectory` entry.
- `family-resolution`: gap filling executes the assigned chain per gap kind; `PartialRoots::Some` validation phases and the all-filled short-circuit are unchanged.
- `git-discovery`: `Scope` leaves the generic framework interface (crate-private, re-export removed); scope selection remains the Git discoverer's argument via the `SCOPE_*` constants.

Sequencing: written against `add-environment-input` (snapshot capture feeds env entries and the `UserDirectory` entry identically in live and supplied modes).

## Impact

- `src/lib.rs`: chain/terminus builder state, sequential chain execution in `resolve`/`resolve_tier`, family gap filling through the chain, capture-phase split (declarations at capture, values at reach).
- `src/types.rs`: `ResolverEntry`, `EntrySource`, `AbsenceAction`, `Terminus`, `MissingEntry` error.
- `src/discover.rs`: `Scope` visibility reduction / `VcsDiscovererGit` namespacing (public-interface cleanup, Tier-1 visible).
- `tests/`: chain-order, absence-action, terminus, reach-validation, default-chain identity, and family-gap chain tests, including recording-discoverer controls proving unreached entries never execute.
- Consumers: Cistella can express its closed supplied tier (`AppvarDirectory`/`ExplicitDirectory` with `Fail`) and its never-fail log root (`Terminus::Present`) in library behavior; default-chain consumers unchanged.
