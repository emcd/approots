//! Platform-standard roots through the `directories` primitive.

use std::path::PathBuf;

use directories::BaseDirs;

use crate::Environment;
use crate::types::{
    DirectoryClass, Provenance, ResolutionError, ResolvedRoot, validate_token,
};

/// Sanitizes a name for filename use (lossy, not injective).
#[must_use]
pub fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|character| {
            if character.is_alphanumeric()
                || character == '-'
                || character == '_'
            {
                character
            } else {
                '-'
            }
        })
        .collect()
}

/// Environment inputs captured exactly once for one resolution.
///
/// Both the chosen base and its provenance derive from this snapshot;
/// nothing rereads the live environment afterwards, and the process
/// environment is never mutated around a provider call.
#[derive(Clone, Debug)]
struct PlatformSnapshot {
    /// Raw XDG values per class (Linux override inputs).
    xdg: [Option<PathBuf>; 4],
    /// Captured home directory, when any.
    home: Option<PathBuf>,
}

impl PlatformSnapshot {
    fn capture(base_dirs: Option<&BaseDirs>) -> Self {
        // Native bytes end to end: no lossy string conversion, so
        // a non-UTF8 absolute XDG root survives intact.
        let read = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Self {
            xdg: [
                read("XDG_CONFIG_HOME"),
                read("XDG_STATE_HOME"),
                read("XDG_CACHE_HOME"),
                read("XDG_DATA_HOME"),
            ],
            home: base_dirs.map(|dirs| dirs.home_dir().to_path_buf()),
        }
    }

    /// Derives the base and provenance for one class from the snapshot.
    ///
    /// On Linux a valid absolute XDG value is the override; the
    /// default derives from the captured home, never from a provider
    /// value that may already embed a different XDG read. Elsewhere
    /// the provider default stands (its environment reads are inputs
    /// to the default, not overrides).
    fn base(
        &self,
        class: DirectoryClass,
        provider_default: Option<PathBuf>,
    ) -> (Option<PathBuf>, Provenance) {
        if cfg!(target_os = "linux") {
            let index = match class {
                DirectoryClass::Configuration => 0,
                DirectoryClass::State => 1,
                DirectoryClass::Cache => 2,
                DirectoryClass::Data => 3,
            };
            if let Some(candidate) = &self.xdg[index]
                && candidate.is_absolute()
            {
                return (
                    Some(candidate.clone()),
                    Provenance::SysvarUserDirectory,
                );
            }
            let default = self.home.as_ref().map(|home| match class {
                DirectoryClass::Configuration => home.join(".config"),
                DirectoryClass::State => home.join(".local/state"),
                DirectoryClass::Cache => home.join(".cache"),
                DirectoryClass::Data => home.join(".local/share"),
            });
            return (default, Provenance::DefaultUserDirectory);
        }
        (provider_default, Provenance::DefaultUserDirectory)
    }
}

/// State base on platforms whose provider has no state directory:
/// local application data on Windows, application support on macOS.
/// These are the bases `platformdirs` uses for state there.
fn state_base_fallback(dirs: &BaseDirs) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        Some(dirs.data_local_dir().to_path_buf())
    }
    #[cfg(target_os = "macos")]
    {
        Some(dirs.data_dir().to_path_buf())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = dirs;
        None
    }
}

/// Resolves one platform-standard root with honest provenance.
///
/// The validated application name is appended literally to the
/// captured platform base.
///
/// # Errors
///
/// Returns [`ResolutionError::InvalidName`] for an invalid application
/// name and [`ResolutionError::Unavailable`] when the platform offers
/// no root for `class` (including missing home configuration).
pub fn platform_root(
    application: &str,
    class: DirectoryClass,
) -> Result<ResolvedRoot, ResolutionError> {
    platform_root_with_classes(application, class, false, None)
}

/// Platform root governed by a caller-supplied [`Environment`].
///
/// `None` selects the live process environment (identical to
/// [`platform_root`]). `Some` is authoritative: bases hand-derive
/// from the supplied values per platform (Linux XDG rules, macOS
/// `HOME`-derived `Library/...`, Windows `APPDATA`/`LOCALAPPDATA`)
/// with no provider or user-database consultation; missing or
/// non-absolute required inputs yield `Unavailable`, and Windows
/// derivation may diverge from known folders.
///
/// # Errors
///
/// Same as [`platform_root`].
pub fn platform_root_with_environment(
    application: &str,
    class: DirectoryClass,
    environment: Option<&Environment>,
) -> Result<ResolvedRoot, ResolutionError> {
    platform_root_with_classes(application, class, false, environment)
}

/// Hand-derives a platform base from supplied environment values.
///
/// Pure over the supplied map: the provider is never consulted
/// in supplied mode, so known folders and the passwd database
/// cannot leak in.
fn supplied_base(
    environment: &Environment,
    class: DirectoryClass,
) -> (Option<PathBuf>, Provenance) {
    let read = |name: &str| {
        environment
            .get(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(target_os = "linux") {
        let xdg_name = match class {
            DirectoryClass::Configuration => "XDG_CONFIG_HOME",
            DirectoryClass::State => "XDG_STATE_HOME",
            DirectoryClass::Cache => "XDG_CACHE_HOME",
            DirectoryClass::Data => "XDG_DATA_HOME",
        };
        if let Some(candidate) = read(xdg_name)
            && candidate.is_absolute()
        {
            return (Some(candidate), Provenance::SysvarUserDirectory);
        }
        let default = read("HOME").map(|home| match class {
            DirectoryClass::Configuration => home.join(".config"),
            DirectoryClass::State => home.join(".local/state"),
            DirectoryClass::Cache => home.join(".cache"),
            DirectoryClass::Data => home.join(".local/share"),
        });
        return (default, Provenance::DefaultUserDirectory);
    }
    if cfg!(target_os = "macos") {
        let default = read("HOME").map(|home| match class {
            DirectoryClass::Configuration
            | DirectoryClass::Data
            | DirectoryClass::State => {
                home.join("Library").join("Application Support")
            },
            DirectoryClass::Cache => home.join("Library").join("Caches"),
        });
        return (default, Provenance::DefaultUserDirectory);
    }
    if cfg!(windows) {
        let default = match class {
            DirectoryClass::Configuration | DirectoryClass::Data => {
                read("APPDATA")
            },
            DirectoryClass::Cache | DirectoryClass::State => {
                read("LOCALAPPDATA")
            },
        };
        return (default, Provenance::DefaultUserDirectory);
    }
    (None, Provenance::DefaultUserDirectory)
}

/// Platform root with optional distinct directory classes.
///
/// When `distinct_directory_classes` is set, the class segment is
/// appended beneath the application directory on Windows and macOS,
/// whose provider bases alias several classes onto one root. Linux
/// bases already separate classes, so the flag has no effect there.
///
/// # Errors
///
/// Same as [`platform_root`].
pub(crate) fn platform_root_with_classes(
    application: &str,
    class: DirectoryClass,
    distinct_directory_classes: bool,
    environment: Option<&Environment>,
) -> Result<ResolvedRoot, ResolutionError> {
    validate_token(application)?;
    let (base, provenance) = if let Some(supplied) = environment {
        supplied_base(supplied, class)
    } else {
        let base_dirs = BaseDirs::new();
        let snapshot = PlatformSnapshot::capture(base_dirs.as_ref());
        let provider_default =
            base_dirs.as_ref().and_then(|dirs| match class {
                DirectoryClass::Configuration => {
                    Some(dirs.config_dir().to_path_buf())
                },
                DirectoryClass::State => dirs
                    .state_dir()
                    .map(|path| path.to_path_buf())
                    .or_else(|| state_base_fallback(dirs)),
                DirectoryClass::Cache => Some(dirs.cache_dir().to_path_buf()),
                DirectoryClass::Data => Some(dirs.data_dir().to_path_buf()),
            });
        snapshot.base(class, provider_default)
    };
    let Some(base) = base.filter(|base| base.is_absolute()) else {
        // A relative captured home or provider base must never
        // propagate as a relative platform root.
        return Err(ResolutionError::Unavailable(class));
    };
    let mut path = base.join(application);
    if distinct_directory_classes && cfg!(any(windows, target_os = "macos")) {
        path = path.join(class.segment());
    }
    Ok(ResolvedRoot { path, provenance })
}
