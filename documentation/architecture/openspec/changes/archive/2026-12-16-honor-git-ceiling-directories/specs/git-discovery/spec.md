## MODIFIED Requirements

### Requirement: Hardened Git execution

The library SHALL scrub ambient Git environment influence using a defined prefix-based policy, with one deliberate narrowing-only passthrough: `GIT_CEILING_DIRECTORIES`, when set in the live process, SHALL be re-applied verbatim to the child Git environment after scrubbing (including empty or relative entries), so upward repository search follows Git's own ceiling algorithm — the start directory itself is always checked, then ascent stops before entering the first ceiling-listed ancestor. A ceiling-forced cutoff SHALL be genuine discovery absence (flowing through the `Discovery` entry's absence action where a chain is assigned), never a failure outcome, and SHALL NOT convert an unsupported topology the ascent reaches before any ceiling boundary into absence; whichever the ascent reaches first (repository `.git`, submodule `.git` file, or ceiling boundary) decides. The passthrough SHALL be live-process-only: a caller-supplied resolution `Environment` never feeds subprocess environments, so ceiling values inside a supplied environment are inert. The library SHALL treat missing Git and failed commands as explicit outcomes, and define behavior for bare repositories and unusual common-directory layouts without trusting them silently. Prefix scrubbing is not isolation from arbitrary Git executable or configuration behavior: discovery is an observation, never an authorization.

#### Scenario: Contaminated environment does not divert resolution

- **WHEN** hostile `GIT_*` environment variables are present
- **THEN** discovery either still resolves the correct checkout or returns an explicit failure, never a diverted path.

#### Scenario: Application overrides survive scrubbing

- **WHEN** an application-namespaced override family is set alongside hostile `GIT_*` variables
- **THEN** prefix-based scrubbing removes only the `GIT_*` influence and the whole application override family (every variable under the application's own prefix) remains in effect, without the library knowing any application's prefix.

#### Scenario: Ceiling above the repository does not block discovery

- **WHEN** discovery runs from a nested subdirectory with `GIT_CEILING_DIRECTORIES` naming an ancestor above the repository root
- **THEN** discovery resolves the repository root normally, matching direct Git under the same scrub policy

#### Scenario: Ceiling at the repository root hides it from deeper starts

- **WHEN** discovery runs from a subdirectory below the repository root with the ceiling naming the repository root
- **THEN** discovery reports genuine absence (ascent stops before entering the root), matching direct Git

#### Scenario: Ceiling equal to the start directory still finds the repository

- **WHEN** discovery runs with the ceiling naming the start directory itself, including when the start directory is the repository root
- **THEN** discovery still resolves the repository, because the start directory is always checked and ascent continues above it

#### Scenario: Intermediate ceiling stops the ascent

- **WHEN** the ceiling names an ancestor of the start directory that lies below the repository root
- **THEN** discovery reports genuine absence, matching direct Git

#### Scenario: Linked worktree root versus nested starts under a ceiling

- **WHEN** the ceiling names the linked worktree root and discovery starts at that root
- **THEN** discovery resolves the worktree (start always checked); starting from a nested subdirectory under the same ceiling instead reports genuine absence

#### Scenario: Submodule outcome follows ascent order

- **WHEN** discovery starts at an absorbed submodule directory under a ceiling
- **THEN** the submodule `.git` file is reached first and resolution returns `UnsupportedTopology`; starting below the submodule with the ceiling at the submodule root instead reports genuine absence before the `.git` file is reached
