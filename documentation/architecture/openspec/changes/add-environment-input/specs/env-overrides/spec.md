## ADDED Requirements

### Requirement: Declared capture from supplied environment

When an `Environment` is assigned to the resolver, declared-variable capture SHALL read values from the supplied environment instead of the live process environment. Read-once-per-distinct-name caching, unset-as-absent, zero-length-as-`EmptyPath`, native-byte preservation, and both-shapes validation SHALL apply unchanged over supplied values; declaration checks (`InvalidEnvDeclaration`, `DuplicateEnvDeclaration`) SHALL run at capture exactly as in live mode. A variable absent from the supplied environment SHALL read as unset even when the live process sets it.

#### Scenario: Supplied snapshot supplies the declared root

- **WHEN** a caller declares `State` ← `MYAPP_STATE_DIRECTORY`, assigns an environment setting it to `/supplied/state`, and the live process sets it to `/live/state`
- **THEN** resolution returns `/supplied/state` with `AppvarDirectory` provenance

#### Scenario: Snapshot absence falls through despite live value

- **WHEN** a caller declares a variable that the live process sets but the assigned environment omits
- **THEN** the declaration reads as absent and resolution proceeds to discovery or platform

#### Scenario: Snapshot zero-length still malformed

- **WHEN** a declared variable holds a zero-length value in the assigned environment
- **THEN** capture-at-selection returns `EmptyPath` exactly as in live mode, and the shared read-once cache reuses the supplied value for every class declaring that name
