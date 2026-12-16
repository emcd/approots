## MODIFIED Requirements

### Requirement: Documented precedence

The library SHALL apply, by default, the precedence `caller-supplied explicit root → declared environment value → eligible development/supplied-directory root → platform-standard root` and report which tier supplied each result. Without any declaration the chain is identical to the three-tier order. A caller-assigned resolution chain (see `resolution-chain`) replaces this order; the default chain above is the precedence when none is assigned.

#### Scenario: Explicit root wins with caller provenance

- **WHEN** a caller provides an explicit root and development mode would also be eligible
- **THEN** the library returns the explicit root with `ExplicitDirectory` provenance.

#### Scenario: Declared environment beats repository discovery

- **WHEN** a declared variable holds a valid directory while a repository checkout is also discoverable
- **THEN** the library returns the environment value with `AppvarDirectory` (or `AppvarBase`-composed) provenance and never consults the checkout.

#### Scenario: Environment override beats repository discovery

- **WHEN** a caller passes an absolute override resolved from the environment (for example a per-test temporary state directory) while a repository checkout is also discoverable
- **THEN** the library returns the override and never consults the checkout.
