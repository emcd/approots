//! Core types shared by every resolution path.

use std::{
    fmt::{Display, Formatter},
    path::{Component, Path, PathBuf},
};

/// One conventional directory class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryClass {
    /// Configuration files.
    Configuration,
    /// Mutable application state.
    State,
    /// Disposable cache data.
    Cache,
    /// Durable application data.
    Data,
    /// Conventional temporary directory (ephemeral).
    Temporary,
    /// Per-user runtime directory (ephemeral; lifetime distinct
    /// from durable state).
    Execution,
}

impl DirectoryClass {
    /// Returns the conventional path segment for this class.
    #[must_use]
    pub fn segment(self) -> &'static str {
        match self {
            Self::Configuration => "configuration",
            Self::State => "state",
            Self::Cache => "cache",
            Self::Data => "data",
            Self::Temporary => "temporary",
            Self::Execution => "execution",
        }
    }
}

/// Which genus of discoverer occupies a resolver slot.
///
/// A resolver holds at most one discoverer per genus, so the genus
/// unambiguously addresses per-discoverer argument routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiscovererGenus {
    /// Version-control discoverers (for example Git, Mercurial).
    Vcs,
    /// Development-marker discoverers (for example Cargo, Pyproject).
    Devfile,
}

impl DiscovererGenus {
    /// Returns the stable label naming this genus in diagnostics.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Vcs => "Vcs",
            Self::Devfile => "Devfile",
        }
    }
}

/// Where a resolved root came from. This set is closed: values name
/// the root's source and shape (an exact directory vs a base for
/// layout composition), never any discoverer- or topology-specific
/// concept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance {
    /// Exact directory passed by the calling application.
    ExplicitDirectory,
    /// Base for layout composition passed by the calling application.
    ExplicitBase,
    /// Layout derived from a discovered base.
    Discovery,
    /// Platform per-user root influenced by a system environment variable.
    SysvarUserDirectory,
    /// Computed platform per-user default.
    DefaultUserDirectory,
    /// Platform site-wide root influenced by a system environment
    /// variable.
    SysvarSiteDirectory,
    /// Computed platform site-wide default (platform constant or
    /// live known-folder default).
    DefaultSiteDirectory,
    /// Exact directory read from a caller-declared environment variable.
    AppvarDirectory,
    /// Base for layout composition read from a caller-declared
    /// environment variable.
    AppvarBase,
}

/// A selectable resolution source, mirroring [`Provenance`] names
/// for the sources a caller can choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntrySource {
    /// The per-call explicit argument (reports
    /// [`Provenance::ExplicitDirectory`] when it wins).
    ExplicitDirectory,
    /// The declared exact-directory environment variable for the
    /// class, when declared and set.
    AppvarDirectory,
    /// The declared layout-base environment variable for the
    /// class, when declared and set.
    AppvarBase,
    /// Discovery through registered discoverers. Anchor scope
    /// selection belongs to the discoverer, never to the entry.
    Discovery,
    /// The platform-standard root (reports
    /// [`Provenance::SysvarUserDirectory`] or
    /// [`Provenance::DefaultUserDirectory`] exactly as the
    /// platform tier does today).
    UserDirectory,
    /// The platform site-wide root (reports
    /// [`Provenance::SysvarSiteDirectory`] or
    /// [`Provenance::DefaultSiteDirectory`] exactly as the site
    /// platform tier does).
    SiteDirectory,
}

/// What chain evaluation does when an entry produces no candidate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AbsenceAction {
    /// Proceed to the next entry.
    #[default]
    Continue,
    /// Stop with [`ResolutionError::MissingEntry`].
    Fail,
}

/// One ordered item of a resolution chain.
///
/// Policies govern absence only: a present-but-invalid candidate
/// always produces its typed error when reached, under either
/// action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolverEntry {
    /// The source this entry consults.
    pub source: EntrySource,
    /// The absence action for this entry.
    pub absence: AbsenceAction,
}

impl ResolverEntry {
    /// An entry with the default `Continue` absence action.
    #[must_use]
    pub const fn new(source: EntrySource) -> Self {
        Self {
            source,
            absence: AbsenceAction::Continue,
        }
    }

    /// An entry with an explicit absence action.
    #[must_use]
    pub const fn with_absence(
        source: EntrySource,
        absence: AbsenceAction,
    ) -> Self {
        Self { source, absence }
    }
}

/// What happens when every chain entry continues.
///
/// Terminus is implicit at chain end; it is never an entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Terminus {
    /// No terminal root: exhaustion returns `Unavailable`.
    #[default]
    Absent,
    /// Return this caller-supplied root at exhaustion. Its path
    /// is shape-validated at reach; its provenance is trusted
    /// caller input, returned as supplied.
    Present(ResolvedRoot),
}

/// One resolved root together with its provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedRoot {
    /// The candidate path. It may not exist; resolution creates nothing.
    pub path: PathBuf,
    /// The tier that supplied `path`.
    pub provenance: Provenance,
}

/// A family of per-kind caller-supplied roots with gaps.
///
/// Each `Some` value is a complete directory for its class, used
/// literally after shape validation; each `None` is a gap the library
/// fills through the normal chain.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartialRoots {
    /// Complete Configuration-class directory, when supplied.
    pub configuration: Option<PathBuf>,
    /// Complete State-class directory, when supplied.
    pub state: Option<PathBuf>,
    /// Complete Cache-class directory, when supplied.
    pub cache: Option<PathBuf>,
    /// Complete Data-class directory, when supplied.
    pub data: Option<PathBuf>,
    /// Complete Temporary-class directory, when supplied.
    pub temporary: Option<PathBuf>,
    /// Complete Execution-class directory, when supplied.
    pub execution: Option<PathBuf>,
}

/// A fully resolved family: one root per class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedRoots {
    /// The resolved Configuration-class root.
    pub configuration: ResolvedRoot,
    /// The resolved State-class root.
    pub state: ResolvedRoot,
    /// The resolved Cache-class root.
    pub cache: ResolvedRoot,
    /// The resolved Data-class root.
    pub data: ResolvedRoot,
    /// The resolved Temporary-class root.
    pub temporary: ResolvedRoot,
    /// The resolved Execution-class root.
    pub execution: ResolvedRoot,
}

impl ResolvedRoot {
    /// Appends caller-supplied segments to a resolved root.
    ///
    /// This is a validated token-list join, not [`Path::join`]: every
    /// segment must satisfy the token grammar (non-empty; no
    /// separators, drive/prefix colon, NUL, or `.`/`..`), so an
    /// absolute or otherwise non-token segment can never trigger
    /// [`Path::join`]'s replacement semantics — it is refused instead.
    /// Segments join left to right onto the receiver in order, and
    /// the derived root reports the receiver's provenance unchanged.
    /// An empty segment list returns the root unchanged.
    ///
    /// The receiver is never rewritten: segments append at the byte
    /// level rather than through [`PathBuf::push`], whose documented
    /// normalization of pre-existing `.`/`..` on Windows
    /// verbatim-prefixed receivers would otherwise retarget
    /// symlink-sensitive bases.
    ///
    /// # Errors
    ///
    /// Returns [`ResolutionError::InvalidName`] naming the first
    /// invalid segment.
    pub fn join(
        &self,
        segments: &[&str],
    ) -> Result<ResolvedRoot, ResolutionError> {
        for segment in segments {
            validate_token(segment)?;
        }
        let mut assembled = self.path.as_os_str().to_os_string();
        for segment in segments {
            if needs_separator(&assembled) {
                assembled.push(if cfg!(windows) { "\\" } else { "/" });
            }
            assembled.push(segment);
        }
        Ok(ResolvedRoot {
            path: PathBuf::from(assembled),
            provenance: self.provenance,
        })
    }
}

/// Reports whether a receiver carries a Windows verbatim prefix.
///
/// Native check only: on Windows a verbatim prefix (for example
/// `\\?\C:\...`) recognises backslash solely as the separator,
/// matching `is_verbatim_sep` in the standard library's Windows
/// path parser. Device-namespace (`\\.\`) prefixes are not verbatim
/// and take the ordinary branch. There is intentionally no
/// cross-host emulation: on other platforms a Windows-looking
/// string keeps native separator semantics.
#[cfg(windows)]
fn receiver_is_verbatim(current: &std::ffi::OsStr) -> bool {
    match Path::new(current).components().next() {
        Some(Component::Prefix(prefix)) => prefix.kind().is_verbatim(),
        _ => false,
    }
}

/// Reports whether appending a segment needs a separator first.
///
/// A separator is added unless the receiver is empty (where `push`
/// semantics begin the path with the segment) or already ends in one.
/// On Windows the trailing check is prefix-aware: inside a verbatim
/// receiver only a trailing backslash counts as a separator, so a
/// trailing forward slash still needs a backslash appended. Outside
/// verbatim receivers both separators count on Windows; elsewhere
/// only `/` counts.
fn needs_separator(current: &std::ffi::OsStr) -> bool {
    #[cfg(windows)]
    if receiver_is_verbatim(current) {
        return !matches!(current.as_encoded_bytes().last(), Some(b'\\'));
    }
    let bytes = current.as_encoded_bytes();
    match bytes.last() {
        None => false,
        Some(b'/') => false,
        #[cfg(windows)]
        Some(b'\\') => false,
        _ => true,
    }
}

/// Git checkout topology. A private observation inside the Git
/// discoverer; the public discovery output is a single selected base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GitCheckout {
    /// Root of the current worktree.
    pub worktree_root: PathBuf,
    /// Root of the worktree owning the Git common directory.
    pub common_worktree_root: PathBuf,
    /// The Git common directory itself.
    pub git_common_dir: PathBuf,
}

/// Failure modes of resolution. Absence is not represented here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolutionError {
    /// A supplied path was empty.
    EmptyPath,
    /// An origin directory was not absolute.
    RelativeOriginDirectory(PathBuf),
    /// A name failed the token grammar.
    InvalidName(String),
    /// The `git` executable could not be run.
    GitUnavailable,
    /// A Git command failed for a reason other than absence of a repo.
    GitFailed(String),
    /// The origin directory is not inside a Git repository.
    NotRepository(PathBuf),
    /// A Git layout this crate does not model.
    UnsupportedTopology(String),
    /// A Cargo manifest did not carry the expected package name.
    IdentityMismatch {
        /// The package name the caller required.
        expected: String,
        /// The package name found, when any.
        found: Option<String>,
    },
    /// The checkout root is a virtual Cargo workspace.
    VirtualWorkspace(PathBuf),
    /// A `[package]` table exists but its name is undeterminable.
    UndeterminedPackage(PathBuf),
    /// The platform offers no root for the requested class.
    Unavailable(DirectoryClass),
    /// A layer or manifest could not be read.
    Unreadable(PathBuf),
    /// Two candidates canonicalize to the same target.
    Ambiguous(PathBuf),
    /// A discoverer argument was unknown, or its value invalid.
    InvalidDiscovererArgument {
        /// The discoverer (or genus label) that rejected the argument.
        discoverer: String,
        /// The offending argument key.
        key: String,
        /// The offending argument value.
        value: String,
    },
    /// A second discoverer was registered for an occupied genus.
    DuplicateDiscoverer(DiscovererGenus),
    /// An environment declaration named an unusable variable.
    InvalidEnvDeclaration {
        /// The declared variable name.
        name: String,
        /// Why the name is unusable.
        reason: &'static str,
    },
    /// A second environment variable with the same shape was
    /// declared for one class.
    DuplicateEnvDeclaration(DirectoryClass),
    /// A chain entry tagged `Fail` produced no candidate.
    MissingEntry {
        /// The entry that was absent.
        source: EntrySource,
    },
}

/// Refuses Windows drive-relative and root-relative shapes.
///
/// These consult ambient drive state or replace the base during a
/// join, so they are rejected before any join happens — including
/// the explicit tier's permitted ordinary-relative join. This is a
/// no-op on other platforms, where such spellings are ordinary
/// relative paths. Absolute, non-empty paths pass through unchanged;
/// nothing is canonicalized or otherwise rewritten.
pub(crate) fn refuse_windows_ambient_shape(
    path: &Path,
) -> Result<(), ResolutionError> {
    #[cfg(windows)]
    {
        use std::path::Component;
        let mut components = path.components();
        match components.next() {
            // Drive-relative (C:foo) consults ambient drive state.
            Some(Component::Prefix(_)) => {
                if !matches!(components.next(), Some(Component::RootDir)) {
                    return Err(ResolutionError::InvalidName(
                        path.display().to_string(),
                    ));
                }
            },
            // Root-relative (\foo) replaces the base during a join.
            Some(Component::RootDir) => {
                return Err(ResolutionError::InvalidName(
                    path.display().to_string(),
                ));
            },
            _ => {},
        }
    }
    let _ = path;
    Ok(())
}

/// Refuses empty and relative root shapes.
///
/// Windows ambient-dependent shapes are refused first: on Windows
/// they are not absolute, so an absoluteness check alone would
/// misreport them as ordinary relative paths.
pub(crate) fn validate_root_shape(path: &Path) -> Result<(), ResolutionError> {
    if path.as_os_str().is_empty() {
        return Err(ResolutionError::EmptyPath);
    }
    refuse_windows_ambient_shape(path)?;
    if !path.is_absolute() {
        return Err(ResolutionError::RelativeOriginDirectory(
            path.to_path_buf(),
        ));
    }
    Ok(())
}

impl Display for ResolutionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyPath => write!(formatter, "supplied path is empty"),
            Self::RelativeOriginDirectory(path) => write!(
                formatter,
                "origin directory {} is not absolute",
                path.display()
            ),
            Self::InvalidName(name) => {
                write!(formatter, "invalid name {name:?}")
            },
            Self::GitUnavailable => {
                write!(formatter, "git executable unavailable")
            },
            Self::GitFailed(message) => {
                write!(formatter, "git command failed: {message}")
            },
            Self::NotRepository(path) => write!(
                formatter,
                "{} is not inside a git repository",
                path.display()
            ),
            Self::UnsupportedTopology(message) => {
                write!(formatter, "unsupported git topology: {message}")
            },
            Self::IdentityMismatch { expected, found } => write!(
                formatter,
                "expected package {expected:?}, found {found:?}"
            ),
            Self::VirtualWorkspace(path) => write!(
                formatter,
                "{} is a virtual cargo workspace",
                path.display()
            ),
            Self::UndeterminedPackage(path) => write!(
                formatter,
                "{} has a package table with an undeterminable name",
                path.display()
            ),
            Self::Unavailable(class) => {
                write!(formatter, "no platform root for {class:?}")
            },
            Self::InvalidDiscovererArgument {
                discoverer,
                key,
                value,
            } => write!(
                formatter,
                "invalid argument {key:?}={value:?} for discoverer {discoverer}"
            ),
            Self::DuplicateDiscoverer(genus) => write!(
                formatter,
                "duplicate discoverer for genus {}",
                genus.label()
            ),
            Self::InvalidEnvDeclaration { name, reason } => write!(
                formatter,
                "invalid environment declaration {name:?}: {reason}"
            ),
            Self::DuplicateEnvDeclaration(class) => write!(
                formatter,
                "duplicate environment declaration for {class:?}"
            ),
            Self::MissingEntry { source } => write!(
                formatter,
                "required resolution entry is absent: {source:?}"
            ),
            Self::Unreadable(path) => {
                write!(formatter, "cannot read {}", path.display())
            },
            Self::Ambiguous(path) => {
                write!(
                    formatter,
                    "ambiguous candidates collapse to {}",
                    path.display()
                )
            },
        }
    }
}

impl std::error::Error for ResolutionError {}

/// Validates one joined path segment against the token grammar.
///
/// # Errors
///
/// Returns [`ResolutionError::InvalidName`] for empty names, names with
/// separators, Windows prefixes or alternate-data-stream colons, NUL
/// bytes, and the traversal-only `.` / `..` names.
pub fn validate_token(name: &str) -> Result<(), ResolutionError> {
    let invalid = name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', ':', '\0']);
    if invalid {
        return Err(ResolutionError::InvalidName(name.to_string()));
    }
    Ok(())
}

/// Validates a layout override as relative components beneath a root.
///
/// # Errors
///
/// Returns [`ResolutionError::InvalidName`] for rooted, prefixed, or
/// traversal components and for an empty override.
pub fn validate_relative_components(
    path: &Path,
) -> Result<(), ResolutionError> {
    if path.as_os_str().is_empty() {
        return Err(ResolutionError::EmptyPath);
    }
    for component in path.components() {
        match component {
            Component::Normal(_) => {},
            _ => {
                return Err(ResolutionError::InvalidName(
                    path.display().to_string(),
                ));
            },
        }
    }
    Ok(())
}

/// Normalizes a path lexically without touching the filesystem.
#[must_use]
pub fn normalize_lexical(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                normalized.pop();
            },
            Component::CurDir => {},
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}
