# env-overrides

## Purpose

Opt-in per-class environment variable declarations that the library reads as override roots, with shape-aware validation, single-read capture, and environment provenance.

## Requirements

### Requirement: Declared environment overrides


The library SHALL let callers declare, per directory class, one environment variable name per shape: at most one exact directory and at most one layout base. Declaring the same shape twice for one class SHALL be a typed `DuplicateEnvDeclaration` refusal; a variable name that is empty or contains `=` or NUL SHALL be a typed `InvalidEnvDeclaration` refusal. A single class MAY declare both shapes, including the same variable name for both. Both declaration checks run when the declared environment is captured: once per single-class resolve for the resolved class, or once per family resolve for the gap kinds only (after `Some` validation and the all-filled short-circuit, never per nested gap fill). Value validation runs when the corresponding resolution-chain entry is reached: a present-but-invalid value from a reached entry is a typed refusal, while an entry a winning earlier entry never reaches SHALL NOT validate its value (winner-masks-loser, consistent with explicit-root masking). Values SHALL be read once per distinct variable name with native preservation (`var_os`, never lossy conversion), and the cached value (including absence) SHALL be reused for every class declaring that name; per-class shape validation and provenance still apply independently. Cache keys are the exact declared names. Windows may resolve case aliases to the same OS variable, but different declared spellings are separate cache keys and separate reads; no equality guarantee across reads under mutation. One read per name per capture is guaranteed; an atomic process-wide snapshot is not claimed. Non-UTF8 values survive byte-identically through the native read. An unset variable reads as absent and falls through; a zero-length value is malformed and returns the explicit tier's `EmptyPath` refusal, so an accidental `VAR=` (for example from an unset shell expansion without `set -u`) fails loudly instead of silently falling through to another tier. Any other value — including whitespace-only — validates exactly like its explicit counterpart (exact-directory declarations like the explicit tier, base declarations like an explicit base: absolute and non-empty, Windows ambient-dependent shapes refused, relative values joined against `origin`, typed error when relative with no origin) and reports `AppvarDirectory` or `AppvarBase` provenance respectively. Under the default resolution chain, precedence SHALL be caller-supplied explicit root → declared exact directory → declared layout base → discovery/development root → platform-standard root; a `PartialRoots::Some` value beats the environment for its kind. Under a caller-assigned chain, entry order governs (see `resolution-chain`). A caller-supplied explicit root for the resolved class masks that class's declared variables entirely only under the explicit-first shortcut: `ExplicitDirectory` as the first entry with an explicit argument present wins with no capture (in particular under the default chain, where the explicit entry is first) — no value and no declaration is read. In every other chain shape, capture (reads and declaration checks, but not value validation) occurs before entry evaluation when the chain contains an `Appvar*` entry, and declaration errors preempt even a later `ExplicitDirectory` entry (see `resolution-chain` capture requirement). Declared variables for classes a resolve does not touch SHALL NOT be read. The same variable name may back multiple classes: it is read once, and the cached value (including absence) is reused for every class declaring that name. Returned environment roots are literal candidates with no expansion, like every other tier.

#### Scenario: Declared exact directory supplies the root

- **WHEN** a caller declares `State` ← `LITRPG_STATE_DIRECTORY` as an exact directory, sets it to an absolute directory, and resolves with no explicit root
- **THEN** the library returns that directory with `AppvarDirectory` provenance without consulting discovery or platform.

#### Scenario: Declared base composes layout

- **WHEN** a caller declares a base variable (for example a `--prefix`-style root) holding an absolute directory
- **THEN** layout composition beneath it behaves exactly like an explicit base, reported with `AppvarBase` provenance.

#### Scenario: Exact directory beats layout base

- **WHEN** a caller declares both an exact directory and a layout base for one class, and both hold valid absolute values
- **THEN** the library returns the exact directory with `AppvarDirectory` provenance; the base entry is not reached.

#### Scenario: Reached invalid value is refused

- **WHEN** a caller declares both shapes for one class, the exact variable is unset, and the reached base value is malformed (for example a relative value with no `origin`)
- **THEN** the typed refusal returns instead of falling through.

#### Scenario: Unreached invalid value is masked by the winner

- **WHEN** a caller declares both shapes for one class, the exact directory holds a valid absolute value, and the unreached base holds a malformed value
- **THEN** the exact directory wins with no error, because the base entry is never reached and its value never validates.

#### Scenario: Explicit beats environment

- **WHEN** a caller passes an explicit root while the declared variable is also set
- **THEN** the library returns the explicit root with `ExplicitDirectory` provenance.

#### Scenario: Explicit masks a malformed same-kind value

- **WHEN** under the default chain a caller passes an explicit root while the declared variable for that class holds a malformed value
- **THEN** the explicit root wins with no error, because the declared value is never read or validated.

#### Scenario: Explicit masks declaration problems

- **WHEN** under the default chain a caller passes an explicit root while the class's declaration is invalid (empty name) or duplicated
- **THEN** the explicit root wins with no error, because the declaration is never captured.

#### Scenario: Unset environment falls through

- **WHEN** neither declared variable for a class is set
- **THEN** resolution proceeds as if undeclared, reaching discovery or platform.

#### Scenario: Zero-length environment is an error, not absence

- **WHEN** a declared variable holds a zero-length value
- **THEN** the library returns the explicit tier's `EmptyPath` refusal rather than falling through. (A whitespace-only value is non-empty and validates as a relative path.)

#### Scenario: Invalid environment value is a typed refusal

- **WHEN** a declared variable holds a relative value with no `origin`, or a Windows ambient-dependent shape
- **THEN** the library returns the same typed refusal the corresponding explicit shape returns.

#### Scenario: Invalid declaration is refused

- **WHEN** a caller declares an empty or `=`-containing variable name, or declares the same shape twice for one class
- **THEN** capture returns `InvalidEnvDeclaration` or `DuplicateEnvDeclaration` before any tier resolves.

#### Scenario: Non-UTF8 values survive natively

- **WHEN** a declared variable holds a non-UTF8 absolute path
- **THEN** the returned root preserves its bytes exactly with environment provenance.

#### Scenario: Shared variable supplies two classes

- **WHEN** the same variable holds a valid absolute directory and is declared for both State and Cache
- **THEN** each class resolves that directory with environment provenance from a single read of the shared name.

#### Scenario: Undeclared classes are untouched

- **WHEN** a caller declares an override for one class and resolves another
- **THEN** the other class resolves with byte-identical paths to a resolution without any declaration, and the other class's variables are never read.

### Requirement: Declared capture from supplied environment

When an `Environment` is assigned to the resolver, declared-variable capture SHALL read values from the supplied environment instead of the live process environment, subject to the `resolution-chain` capture-eligibility and reach-validation rules: capture (read-once per distinct name plus declaration checks) occurs only when the capture phase runs, and values validate only when their chain entry is reached — the both-shapes-validate-first barrier of the fixed chain does not apply under sequential chain evaluation. Unset-as-absent, zero-length-as-`EmptyPath` (when reached), and native-byte preservation SHALL apply unchanged over supplied values; declaration checks (`InvalidEnvDeclaration`, `DuplicateEnvDeclaration`) SHALL run at capture exactly as in live mode. A variable absent from the supplied environment SHALL read as unset even when the live process sets it.

#### Scenario: Supplied snapshot supplies the declared root

- **WHEN** a caller declares `State` ← `MYAPP_STATE_DIRECTORY`, assigns an environment setting it to `/supplied/state`, and the live process sets it to `/live/state`
- **THEN** resolution returns `/supplied/state` with `AppvarDirectory` provenance

#### Scenario: Snapshot absence falls through despite live value

- **WHEN** a caller declares a variable that the live process sets but the assigned environment omits
- **THEN** the declaration reads as absent and resolution proceeds to discovery or platform

#### Scenario: Snapshot zero-length still malformed when reached

- **WHEN** a declared variable holds a zero-length value in the assigned environment and its entry is reached
- **THEN** capture-at-reach returns `EmptyPath` exactly as in live mode, and the shared read-once cache reuses the supplied value for every class declaring that name

#### Scenario: Unreached snapshot malformed value is masked

- **WHEN** both shapes are declared for one class, the assigned environment holds a valid exact directory and a malformed base, and the exact entry wins
- **THEN** resolution succeeds with the exact directory; the unreached base value from the snapshot never validates
