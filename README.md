# approots

[![Tests Status](https://github.com/emcd/approots/actions/workflows/tester.yaml/badge.svg?branch=master&event=push)](https://github.com/emcd/approots/actions/workflows/tester.yaml)
[![Project License](https://img.shields.io/badge/license-Apache--2.0-blue)](https://spdx.org/licenses/Apache-2.0.html)
[![Package Version](https://img.shields.io/crates/v/approots)](https://crates.io/crates/approots/)
[![Documentation](https://docs.rs/approots/badge.svg)](https://docs.rs/approots/)

📁 **Resolves platform-standard application directories on Linux, macOS,
and Windows.** The library answers one question — *where should this
application keep a given directory?* It only resolves candidate
directories: it never creates, modifies, or deletes anything on the
filesystem.

Followed conventions and standards include:
- [Apple file-system conventions](https://developer.apple.com/documentation/foundation/using-the-file-system-effectively)
- [Windows Known Folders](https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid)
- [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir/latest/)

## Key Features ⭐

- **Platform-standard user & site roots:** Resolves durable (`Cache`,
  `Configuration`, `Data`, `State`) and ephemeral (`Temporary`, `Execution`)
  directories on Linux (XDG/FHS), macOS (Apple conventions), and Windows
  (Known Folders), reporting explicit `Provenance` on every result.
- **Opt-in overrides & discovery:** Layer explicit paths, declared
  environment variables (exact directory or layout base), ordered candidate
  bases, and pluggable VCS/project-marker discovery (Git and `Cargo.toml`
  built in, honoring `GIT_CEILING_DIRECTORIES`).
- **Configurable precedence chain:** Use the default tier order or assign
  your own via `assign_resolver_entries`, fail fast on missing required tiers
  (`AbsenceAction::Fail`), or set a fallback terminus — unreached tiers never
  run.
- **Deterministic environment snapshots:** Pass an explicit `Environment`
  snapshot instead of reading live process state for hermetic tests and
  embedded callers.
- **Pure path resolution with checked appendages:** Never creates, modifies,
  or deletes filesystem state; derive validated relative subpaths (such as
  `logs/<op-id>`) beneath any resolved root.

## Installation 📦

Add the crate to your project:

```sh
cargo add approots
```

## Usage 💡

Production use needs no setup: with no discoverers registered and no
variables declared, one call goes straight to platform-standard directories:

```rust
use approots::{DirectoryClass, Resolver};

let resolved = Resolver::new("myapp")?.resolve(DirectoryClass::State, None, None)?;
```

Opt in to checkout discovery and an environment override by registering
discoverers and declaring a variable on the builder. The declared variable
is looked up before discovery; resolution then proceeds from the origin
directory you pass, falling back to platform-standard locations:

```rust
use std::path::Path;
use approots::{
    DevfileDiscovererCargo, DirectoryClass, Resolver, VcsDiscovererGit,
};

let resolved = Resolver::new("myapp")?
    .register_vcs(VcsDiscovererGit)?
    .register_devfile(DevfileDiscovererCargo)?
    .env_directory(DirectoryClass::State, "MYAPP_STATE_DIRECTORY")
    .resolve(
        DirectoryClass::State,
        None,
        Some(Path::new("/home/user/src/myapp")),
    )?;

println!("{} {:?}", resolved.path.display(), resolved.provenance);
```

A supplied `Environment` replaces live reads entirely — absence in the
snapshot masks live values — which suits tests and embedded callers. Capture
the process environment once, tweak it, and resolve deterministically
thereafter:

```rust
use approots::Environment;

let environment = Environment::from_process()
    .with("XDG_STATE_HOME", "/alt/state")
    .without("HOME");
let resolved = Resolver::new("myapp")?
    .assign_environment(environment)
    .resolve(DirectoryClass::State, None, None)?;
```

An assigned chain replaces the default order; entries that lose never
execute, and `Fail` turns absence into `MissingEntry`. Here discovery must
succeed and the platform tier is never consulted:

```rust
use approots::{AbsenceAction, EntrySource, ResolverEntry};

let resolved = Resolver::new("myapp")?
    .register_vcs(VcsDiscovererGit)?
    .assign_resolver_entries(vec![
        ResolverEntry::with_absence(EntrySource::Discovery, AbsenceAction::Fail),
    ])
    .resolve(DirectoryClass::State, None, Some(Path::new("/src/myapp")))?;
```

## How Resolution Works

A **directory class** is a kind of application-related directory: the durable
`Cache`, `Configuration`, `Data`, and `State` classes, plus the ephemeral
`Temporary` (conventional temp directory) and `Execution` (per-user runtime
directory) classes. Every resolution asks for one class at a time (or one of
each, through a whole-family call), and the class decides which conventional
location applies.

**Provenance** is what determined a particular directory from the resolver —
where it came from and in what shape (for example `ExplicitDirectory` when
the caller passed a path, `AppvarDirectory` when a declared environment
variable supplied it, `Discovery` when a discoverer found the base, or
`DefaultUserDirectory` for a computed platform default). Every returned
directory carries exactly one provenance value, so callers can match on
source instead of re-deriving it.

Resolution follows one precedence chain — the first tier that yields a
directory wins — and callers may assign their own ordered chain:

| Tier | When it participates | Provenance reported |
|------|----------------------|---------------------|
| Explicit argument | the caller passes a path | `ExplicitDirectory` |
| Declared environment variable, exact directory | the caller declared a variable holding a directory, and it is set | `AppvarDirectory` |
| Declared environment variable, layout base | the caller declared a variable holding a base, and it is set | `AppvarBase` |
| Discovery | a discoverer is registered | `Discovery` |
| Platform user default | where the class and platform define a user form | `SysvarUserDirectory` or `DefaultUserDirectory` |
| Platform site default | after the user tier, where the platform defines one | `SysvarSiteDirectory` or `DefaultSiteDirectory` |

Only the platform tiers participate by default, each conditional on the
class and platform defining that form; every other tier is opt-in.
`Execution` has no platform form on Windows and no site form anywhere, so it
stays unavailable at the platform tiers there unless supplied explicitly,
declared via environment, produced by an earlier chain entry, or covered by a
present terminus. For ephemeral candidates the library only derives paths:
ownership, permission, and lifetime verification at use remain the caller's.

## Documentation 📚

- [API documentation on docs.rs](https://docs.rs/approots)
- [Local structures guide](https://github.com/emcd/approots/blob/master/documentation/examples/local-structures.md)
- [Changelog](https://github.com/emcd/approots/blob/master/CHANGELOG.md)

## Contribution 🤝

Contribution to this project is welcome! However, it must follow the [code of
conduct](https://emcd.github.io/documentation-common/v1/sphinx-html/common/conduct.html)
for the project.

Please file bug reports and feature requests in the [issue
tracker](https://github.com/emcd/approots/issues) or submit
[pull requests](https://github.com/emcd/approots/pulls) to
improve the source code or documentation.

For development guidance and standards, please see the [development
guide](https://emcd.github.io/documentation-common/v1/sphinx-html/common/contribution.html).

## Additional Indicia

[![Last Commit](https://img.shields.io/github/last-commit/emcd/approots)](https://github.com/emcd/approots/)
[![Copier](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/copier-org/copier/master/img/badge/badge-grayscale-inverted-border-orange.json)](https://github.com/copier-org/copier)
[![pre-commit](https://img.shields.io/badge/pre--commit-enabled-brightgreen?logo=pre-commit)](https://github.com/pre-commit/pre-commit)
[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![Downloads](https://img.shields.io/crates/d/approots)](https://crates.io/crates/approots/)

## Other Projects by This Author 🌟

* [agentmux](https://github.com/emcd/agentmux/) ([agentmux](https://crates.io/crates/agentmux) on crates.io)

  📡 Provides **relays for inter-agent communication** and a single pane of glass for managing multiple agent harness sessions.
* [cistella](https://github.com/emcd/cistella/) ([cistella](https://crates.io/crates/cistella) on crates.io)

  🧺 A **sandboxing application** which **isolates agent sessions** via various technologies.
* [nb-mcp-server](https://github.com/emcd/nb-mcp-server/) ([nb-mcp-server](https://crates.io/crates/nb-mcp-server) on crates.io)

  📓 An MCP server for `nb` notebooks offering **LLM-friendly note-taking**.
* [python-accretive](https://github.com/emcd/python-accretive/) ([accretive](https://pypi.org/project/accretive/) on PyPI)

  🌌 A Python library package which provides **accretive data structures** - collections which can grow but never shrink.
* [python-classcore](https://github.com/emcd/python-classcore/) ([classcore](https://pypi.org/project/classcore/) on PyPI)

  🏭 A Python library package which provides **foundational class factories and decorators** for providing classes with attributes immutability and concealment and other custom behaviors.
* [python-detextive](https://github.com/emcd/python-detextive/) ([detextive](https://pypi.org/project/detextive/) on PyPI)

  🕵️ A Python library which provides consolidated text detection capabilities for reliable content analysis. Offers MIME type detection, character set detection, and line separator processing.
* [python-dynadoc](https://github.com/emcd/python-dynadoc/) ([dynadoc](https://pypi.org/project/dynadoc/) on PyPI)

  📝 A Python library package which bridges the gap between **rich annotations** and **automatic documentation generation** with configurable renderers and support for reusable fragments.
* [python-falsifier](https://github.com/emcd/python-falsifier/) ([falsifier](https://pypi.org/project/falsifier/) on PyPI)

  🎭 A very simple Python library package which provides a **base class for falsey objects** - objects that evaluate to `False` in boolean contexts.
* [python-frigid](https://github.com/emcd/python-frigid/) ([frigid](https://pypi.org/project/frigid/) on PyPI)

  🔒 A Python library package which provides **immutable data structures** - collections which cannot be modified after creation.
* [python-ictr](https://github.com/emcd/python-ictr/) ([ictr](https://pypi.org/project/ictr/) on PyPI)

  🪶 **Non-Intrusive Debugging** - A Python library which provides flavored traces, configuration hierarchies, customized outputs, and ready-made recipes for logging and debug printing.

## License 📄

This project is licensed under the terms of the Apache-2.0 license.
