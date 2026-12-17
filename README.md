# approots

[![Tests Status](https://github.com/emcd/approots/actions/workflows/tester.yaml/badge.svg?branch=master&event=push)](https://github.com/emcd/approots/actions/workflows/tester.yaml)
[![Project License](https://img.shields.io/badge/license-Apache--2.0-blue)](https://spdx.org/licenses/Apache-2.0.html)
[![Package Version](https://img.shields.io/crates/v/approots)](https://crates.io/crates/approots/)
[![Documentation](https://docs.rs/approots/badge.svg)](https://docs.rs/approots/)

The `approots` library answers one question — *where should this application
keep a given directory?* It resolves platform-standard locations on Linux,
macOS, and Windows. It optionally accepts explicit paths, environment
variables, bases discovered from version control and development markers, and a
caller-supplied environment snapshot. Resolution order is configurable: the
documented precedence chain below is the default, and callers may assign their
own ordered chain with per-entry absence handling. The library only resolves
candidate directories: it never creates, modifies, or deletes anything on the
filesystem. Custom appendages can be joined to resolved paths.

Followed conventions and standards include:
- [Apple file-system conventions](https://developer.apple.com/documentation/foundation/using-the-file-system-effectively)
- [Windows Known Folders](https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid)
- [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir/latest/)
## Introduction

A **directory class** is a kind of application-related directory: the
durable `Cache`, `Configuration`, `Data`, and `State` classes, plus the
ephemeral `Temporary` (conventional temp directory) and `Execution`
(per-user runtime directory) classes. Every resolution asks for one
class at a time (or one of each, through a whole-family call), and the class
decides which conventional location applies.

**Provenance** is what determined a particular directory from the resolver. For
example, it can be `ExplicitDirectory` (the caller passed a path),
`AppvarDirectory` (a declared environment variable supplied it), `Discovery` (a
discoverer found the base it was composed under), or `DefaultUserDirectory` (a
computed platform default). Every returned directory carries exactly one
provenance value, so callers can match on source instead of re-deriving it.

Resolution follows one precedence chain. The first tier that yields a
directory wins:

| Tier | When it participates | Provenance reported |
|------|----------------------|---------------------|
| Explicit argument | the caller passes a path | `ExplicitDirectory` |
| Declared environment variable, exact directory | the caller declared a variable holding a directory, and it is set | `AppvarDirectory` |
| Declared environment variable, layout base | the caller declared a variable holding a base, and it is set | `AppvarBase` |
| Discovery | a discoverer is registered | `Discovery` |
| Platform user default | where the class and platform define a user form | `SysvarUserDirectory` or `DefaultUserDirectory` |
| Platform site default | after the user tier, where the platform defines one | `SysvarSiteDirectory` or `DefaultSiteDirectory` |

Only the platform tiers participate by default, and each is conditional on
the class and platform defining that form; every other tier is opt-in — pass an
argument, declare a variable, register a discoverer, or leave the tier out
entirely. The table reads top-down: where both environment shapes are
declared, an exact directory outranks a base-derived directory.

The two platform tiers are conditional per class and platform. `Execution`
has no platform form on Windows (unavailable at both platform tiers) and no
site form anywhere, so a whole-family call there fails atomically with
`Unavailable(Execution)` unless that gap is supplied explicitly, declared via
environment, produced by an earlier chain entry, or covered by a present
terminus. Explicit arguments, declared variables, and discovery still resolve
`Execution` on Windows. For ephemeral candidates the library only derives
paths: ownership, permission, and lifetime verification at use remain the
caller's. Migrating whole-family callers: `PartialRoots` input literals must
add the `temporary`/`execution` fields or spread `..Default::default()`;
`ResolvedRoots` is an output type with no `Default` and always carries all
six fields.

The tiers form the default resolution chain, and the chain itself is
assignable with `assign_resolver_entries`: reorder or omit entries, require
an entry with `AbsenceAction::Fail` (absence then returns a typed
`MissingEntry` naming the source instead of falling through), and assign a
fallback root with `assign_terminus`. Evaluation is sequential — once an
entry produces a root, later entries are never consulted, so an unreached
environment value or discoverer never validates or executes.

## Features

- Platform directories: standard per-OS locations on Linux, macOS,
  and Windows, reporting whether each came from the environment or a
  default.
- Opt-in discovery: Git support is built in, and discovery is
  generic — Mercurial or proprietary systems implement the same
  discoverer interface. Nothing is ever searched unless you opt in.
- Opt-in environment overrides: declare an exact directory and/or a
  layout base per class and the library reads, validates, and reports
  them like any other tier, exact directory first.
- Caller-supplied environment: resolve against an `Environment`
  snapshot (`empty`/`from_process`, tweaked with `with`/`without`)
  instead of the live process. The snapshot is authoritative for
  platform derivation and declared-variable capture; subprocess
  environments are never fed from it.
- Configurable resolution chain: assign entry order and per-entry
  absence actions (`Continue` or fail with `MissingEntry`), omit
  tiers entirely, and provide a terminus fallback root.
- Git ceiling honoring: discovery follows a live
  `GIT_CEILING_DIRECTORIES` exactly like direct Git (the one
  narrowing-only passthrough in an otherwise fully scrubbed child
  environment).
- Ephemeral classes and a site tier: `Temporary` and `Execution`
  resolvable through explicit, environment, and discovery tiers on
  every platform, plus site-wide platform roots
  (`SysvarSiteDirectory`/`DefaultSiteDirectory`) reached after the
  user tier — XDG system lists and FHS locations on Linux,
  `/Library/...` on macOS, `ProgramData` on Windows. `Execution`
  has no site form anywhere and no Windows platform form.
- Ordered directory bases: supply several candidate bases as
  one closed list and resolve them in precedence order. An
  unreadable entry is reported as an error rather than silently
  skipped.
- Validated subpath appendages: derive `logs/<op-id>`-style
  subdirectories beneath any resolved directory through one checked
  join.

Custom layouts by directory class are supported; see
[local structures](documentation/examples/local-structures.md).

## Installation

Add the crate to your project:

```sh
cargo add approots
```

## Usage

`Resolver` follows the builder pattern: each option returns a configured
resolver, ending in `resolve` for one class or `resolve_partially_explicit` for
the whole family at once.

```rust
use std::path::Path;
use approots::{
    DevfileDiscovererCargo, DirectoryClass, Resolver, VcsDiscovererGit,
};

// The builder accumulates one configured resolver.
let resolved = Resolver::new( "myapp" )? // validates the application name
    .register_vcs( VcsDiscovererGit )? // opt in to Git-based discovery
    .register_devfile( DevfileDiscovererCargo )? // validate discovered Cargo roots
    // Declare a State override looked up before discovery.
    .env_directory( DirectoryClass::State, "MYAPP_STATE_DIRECTORY" )
    .resolve(
        DirectoryClass::State, // the class to resolve
        // No explicit path: try the declared environment first,
        // then discover from the start directory below,
        // then fall back to platform-standard locations.
        None, // no caller-supplied directory for this call
        Some( Path::new( "/home/user/src/myapp" ) ), // where discovery starts
    )?;

println!( "{} {:?}", resolved.path.display( ), resolved.provenance );
```

Production use is the common case and needs no setup: with no discoverers
registered and no variables declared, the same `resolve` call goes straight to
platform-standard directories. The example above adds checkout discovery and
one environment override on top — Git and `Cargo.toml` support are included,
and other version-control systems plug into the same interface. See the
crate-level documentation (`cargo doc --open approots`) for the full contract.

Two further builder options cover controlled and custom resolution. A
supplied `Environment` replaces live reads entirely (absence in the snapshot
masks live values), which suits tests and embedded callers:

```rust
use approots::Environment;

// Capture now, tweak, and resolve deterministically thereafter.
let environment = Environment::from_process()
    .with( "XDG_STATE_HOME", "/alt/state" )
    .without( "HOME" );
let resolved = Resolver::new( "myapp" )?
    .assign_environment( environment )
    .resolve( DirectoryClass::State, None, None )?;
```

An assigned chain replaces the default order; entries that lose never
execute, and `Fail` turns absence into `MissingEntry`:

```rust
use approots::{AbsenceAction, EntrySource, ResolverEntry};

// Discovery must succeed; the platform tier is never consulted.
let resolved = Resolver::new( "myapp" )?
    .register_vcs( VcsDiscovererGit )?
    .assign_resolver_entries( vec![
        ResolverEntry::with_absence(
            EntrySource::Discovery, AbsenceAction::Fail ),
    ] )
    .resolve( DirectoryClass::State, None, Some( Path::new( "/src/myapp" ) ) )?;
```

## Additional Badges

[![Last Commit](https://img.shields.io/github/last-commit/emcd/approots)](https://github.com/emcd/approots/)
[![Copier](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/copier-org/copier/master/img/badge/badge-grayscale-inverted-border-orange.json)](https://github.com/copier-org/copier)
[![pre-commit](https://img.shields.io/badge/pre--commit-enabled-brightgreen?logo=pre-commit)](https://github.com/pre-commit/pre-commit)
[![Downloads](https://img.shields.io/crates/d/approots)](https://crates.io/crates/approots/)

## Contribution

Contribution to this project is welcome! However, it must follow the [code of
conduct](https://emcd.github.io/documentation-common/v1/sphinx-html/common/conduct.html)
for the project.

Please file bug reports and feature requests in the [issue
tracker](https://github.com/emcd/approots/issues) or submit
[pull requests](https://github.com/emcd/approots/pulls) to
improve the source code or documentation.

For development guidance and standards, please see the [development
guide](https://emcd.github.io/documentation-common/v1/sphinx-html/common/contribution.html).

## License

This project is licensed under the terms of the Apache-2.0 license.
