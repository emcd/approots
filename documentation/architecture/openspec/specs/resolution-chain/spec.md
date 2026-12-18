# resolution-chain

## Purpose

Builder-assigned entry lists with per-entry absence actions, source/provenance mirroring, implicit terminus, sequential reach-validation, and typed missing-entry failure.

## Requirements

### Requirement: Builder-assigned resolution chain

The library SHALL let callers assign an ordered resolution chain to a `Resolver` via `assign_resolver_entries(Vec<ResolverEntry>)`, where each entry pairs an `EntrySource` with an `AbsenceAction`. Entry sources SHALL mirror provenance names for caller-selectable sources: `ExplicitDirectory` (the per-call explicit argument), `AppvarDirectory`, `AppvarBase`, `Discovery`, `UserDirectory` (producing `SysvarUserDirectory` or `DefaultUserDirectory` exactly as the user platform tier does today), and `SiteDirectory` (producing `SysvarSiteDirectory` or `DefaultSiteDirectory` exactly as the site platform tier does). `Discovery` entries SHALL carry no Git scope payload; local/common anchor selection remains a discoverer argument. When no chain is assigned, resolution SHALL execute the default chain — `ExplicitDirectory`, `AppvarDirectory`, `AppvarBase`, `Discovery`, `UserDirectory`, `SiteDirectory`, each `Continue` — preserving the fixed precedence before this capability except the enumerated sequential-evaluation deltas: unreached-invalid env masking (see `env-overrides`), error ordering when both a reached malformed env value and invalid discoverer arguments are present (single resolve: env refusal first; valid exact plus malformed base plus invalid arguments: argument refusal, where the former barrier returned the base refusal), and user-tier absence now reaching the terminal site entry instead of terminating (see `platform-roots`). No broader byte-identical claim is made. The explicit argument SHALL be consulted only when an `ExplicitDirectory` entry is reached.

#### Scenario: Assigned order governs the winner

- **WHEN** a caller assigns `[Discovery Continue, UserDirectory Continue]` and resolves inside a checkout where both tiers can produce a root
- **THEN** the discovered layout wins over the platform root regardless of the default order

#### Scenario: Reversed order prefers platform when both viable

- **WHEN** a caller assigns `[UserDirectory Continue, Discovery Continue]` and resolves inside a checkout where both tiers can produce a root
- **THEN** the platform root wins with user-directory provenance and discovery never executes

#### Scenario: Default chain preserves documented precedence

- **WHEN** no chain is assigned and an explicit root, a declared variable, and a checkout are all present and valid
- **THEN** the explicit root wins with `ExplicitDirectory` provenance, exactly as under the fixed precedence

#### Scenario: Explicit entry omitted means explicit argument ignored

- **WHEN** a caller assigns a chain without `ExplicitDirectory` and passes an explicit root to `resolve`
- **THEN** the explicit root is not consulted and the first reached entry decides

#### Scenario: Omitting the site entry forbids site fallback

- **WHEN** a caller assigns a chain ending at `UserDirectory` (no `SiteDirectory`) and resolves `Temporary` on Linux with no valid `TMPDIR`
- **THEN** resolution reaches terminus with the terminal typed outcome instead of `/tmp`, because the site entry was never offered

### Requirement: Per-entry absence actions

Each entry SHALL carry an `AbsenceAction` (`Continue` or `Fail`) governing absence only: `ExplicitDirectory` absent means no explicit argument; `AppvarDirectory`/`AppvarBase` absent means undeclared for the class or the declared value unset; `Discovery` absent means genuine absence; `UserDirectory` absent means user-tier `Unavailable`; `SiteDirectory` absent means no site form for the class/platform or no valid site inputs. `Continue` SHALL proceed to the next entry. `Fail` SHALL stop the chain with a typed `MissingEntry` error carrying the failing entry's `EntrySource`. Present-but-invalid candidates SHALL always produce their typed errors when reached, under either action, and SHALL NOT be treated as absence. Winning roots SHALL report the provenance they report under the default chain; the provenance vocabulary SHALL remain closed.

#### Scenario: Fail on absent explicit argument

- **WHEN** the chain begins with `ExplicitDirectory` tagged `Fail` and a resolve passes no explicit root
- **THEN** resolution returns `MissingEntry` naming `ExplicitDirectory` without consulting later entries

#### Scenario: Fail on absent discovery

- **WHEN** a `Discovery` entry tagged `Fail` runs outside any repository
- **THEN** resolution returns `MissingEntry` naming `Discovery` instead of falling through to the platform entry

#### Scenario: Invalid candidate errors under Continue

- **WHEN** a reached `AppvarDirectory` entry (tagged `Continue`) holds a zero-length value
- **THEN** the `EmptyPath` refusal returns and no later entry is consulted

#### Scenario: Platform exhaustion keeps the legacy error

- **WHEN** the default chain exhausts with no terminus root (see terminus requirement) and the platform entry is unavailable
- **THEN** resolution returns `Unavailable` for the class, as before this capability

#### Scenario: Fail on absent site entry

- **WHEN** the chain ends with `SiteDirectory` tagged `Fail` and the class has no site form (for example `Execution` on Linux) with every earlier entry continuing
- **THEN** resolution returns `MissingEntry` naming `SiteDirectory` instead of the absent-terminus terminal error

### Requirement: Implicit terminus

The library SHALL let callers assign `assign_terminus(Terminus)`; terminus SHALL apply implicitly at chain end and SHALL NOT be a chain entry. `Terminus::Absent` (the default) SHALL preserve terminal-error behavior on exhaustion. `Terminus::Present(ResolvedRoot)` SHALL return the caller-supplied root, with its caller-supplied provenance, when every entry continued. An empty entry list SHALL reach terminus immediately.

#### Scenario: Present terminus supplies never-fail root

- **WHEN** every chain entry continues (for example platform unavailable under an empty supplied environment) and terminus is `Present` with a caller-fixed root
- **THEN** resolution returns that root instead of an error

#### Scenario: Absent terminus preserves errors

- **WHEN** every chain entry continues and terminus is `Absent`
- **THEN** resolution returns the terminal typed error (`Unavailable` for the class) exactly as the unassigned chain does

#### Scenario: Present terminus root is shape-validated at reach

- **WHEN** chain exhaustion reaches `Terminus::Present` carrying a relative or empty path
- **THEN** resolution returns the corresponding typed refusal (`RelativeOriginDirectory` / `EmptyPath`) and never returns the invalid root; a valid root is returned byte-identically with its caller-chosen provenance

### Requirement: Capture eligibility and validation ordering

Declared-value capture SHALL occur at most once per resolve (once per family resolve for eligible gap kinds) under these rules: if the first entry is `ExplicitDirectory` and an explicit argument is present, it wins with no capture, no declaration checks, and no argument validation; otherwise, when the chain contains at least one `Appvar*` entry, declarations for the resolved class (single) or eligible gap kinds (family) are checked and values read once at capture — declaration errors preempt every entry evaluation, including a late `ExplicitDirectory` entry — and when the chain contains no `Appvar*` entry, capture never occurs and declaration problems never surface. Capture reads values only; it SHALL NOT validate values, execute discoverers, or select a tier. Discoverer-argument validation SHALL run exactly once per single resolve at the first trigger: a winning `Appvar*` candidate being accepted, a `Discovery` entry about to execute (preserving the discovery state machine whenever a `Discovery` entry is reached: validation before any discoverer executes, genus order, and absence-versus-failure semantics, after which genuine absence follows the entry's `AbsenceAction` rather than unconditional fallthrough), or a `UserDirectory` or `SiteDirectory` entry producing a root. Explicit wins SHALL NOT trigger it. Family resolution SHALL instead validate discoverer arguments unconditionally in its phase order (after capture, before gap fills; all-filled short-circuit excepted), preserving its atomic-validator contract.

#### Scenario: Omitted explicit entry still captures env

- **WHEN** the assigned chain omits `ExplicitDirectory`, an explicit argument is passed, and a declared variable is set
- **THEN** the explicit argument is ignored, the env entry is reached, and its captured value supplies the root

#### Scenario: No appvar entries means no capture and silent declarations

- **WHEN** the assigned chain has no `Appvar*` entry, the class declares a variable with an invalid name, and resolution reaches the platform entry
- **THEN** the platform root returns with no declaration refusal, because capture never occurred

#### Scenario: Late explicit loses to declaration errors but wins over unreached invalid values

- **WHEN** the chain is `[AppvarDirectory Continue, ExplicitDirectory Continue]`, the class declaration is duplicated, and an explicit argument is present
- **THEN** `DuplicateEnvDeclaration` returns before the explicit entry is reached; without the declaration error and with the env unset, the explicit entry wins with no argument validation

#### Scenario: Malformed reached env beats invalid arguments

- **WHEN** the default chain runs with a malformed reached env value and an invalid discoverer argument bag
- **THEN** the env value's typed refusal returns (value validation precedes the argument-validation trigger), preserving the baseline ordering

#### Scenario: Env winner still validates arguments

- **WHEN** the default chain runs with a valid env candidate and an invalid discoverer argument bag
- **THEN** the argument refusal returns instead of the env root (baseline env-wins validation preserved)

#### Scenario: Site production validates arguments

- **WHEN** an assigned chain of `[SiteDirectory Continue]` (no `Discovery` entry, so no earlier trigger can fire) reaches site production for a class, and a registered discoverer's argument bag is invalid
- **THEN** the argument refusal returns instead of the site root (site production is itself a platform-tier trigger, as user production is; under the default chain the earlier `Discovery` entry's validation would mask a missing site trigger)

### Requirement: Unreached entries never execute

Chain evaluation SHALL be sequential and short-circuiting: once an entry produces a root, later entries SHALL NOT be evaluated — their discoverers SHALL NOT execute and their values SHALL NOT validate (capture reads under the capture requirement are the sole stated exception, and no unreached value is validated). Arguments for registered discoverers SHALL still be validated before the `Discovery` entry executes, exactly as the discovery state machine requires, whenever that entry is reached.

#### Scenario: Winning explicit entry skips discovery entirely

- **WHEN** the chain starts with `ExplicitDirectory` and a valid explicit root is present, with a recording discoverer registered
- **THEN** the explicit root wins and the recorder shows zero invocations

#### Scenario: Winning env entry skips later env validation

- **WHEN** `AppvarDirectory` wins for a class whose `AppvarBase` value is malformed
- **THEN** resolution succeeds with the exact directory and no refusal from the unreached base entry
