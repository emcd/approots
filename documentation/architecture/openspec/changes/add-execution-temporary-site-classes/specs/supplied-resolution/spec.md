## MODIFIED Requirements

### Requirement: Supplied-directory kind resolution

The library SHALL resolve configuration, state, cache, data, temporary, and execution locations relative to an explicitly caller-supplied directory without requiring a repository or marker.

#### Scenario: Resolve beneath supplied directory

- **WHEN** a caller supplies a directory and requests the configuration kind
- **THEN** the library returns the conventional configuration location beneath that directory with `ExplicitBase` provenance and creates nothing.

#### Scenario: Non-repository directory is accepted

- **WHEN** the supplied directory is not a Git checkout
- **THEN** resolution still succeeds for all kinds without attempting repository discovery.
