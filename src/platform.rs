//! Platform-standard roots through the `directories` primitive.

use std::ffi::OsString;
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
/// Lazily-initialized live capture shared across the platform
/// tiers reached by one resolve (and across family gap fills).
///
/// The environment snapshot is built on first platform-tier
/// reach; the `directories` user provider is constructed only
/// when a reached user-tier input actually needs it, so
/// site-only and earlier-winner resolutions never consult it.
pub(crate) struct PlatformCapture {
    snapshot: std::sync::OnceLock<PlatformSnapshot>,
}

impl PlatformCapture {
    pub(crate) fn new() -> Self {
        Self {
            snapshot: std::sync::OnceLock::new(),
        }
    }

    fn snapshot(&self) -> &PlatformSnapshot {
        self.snapshot.get_or_init(PlatformSnapshot::capture_env)
    }
}

#[cfg(test)]
pub(crate) static CAPTURE_COUNT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
pub(crate) static PROVIDER_COUNT: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[derive(Debug)]
struct PlatformSnapshot {
    /// Raw XDG values per class (Linux override inputs).
    xdg: [Option<PathBuf>; 4],
    /// Lazily resolved user provider (constructed on first
    /// user-tier need; site-only reaches never touch it).
    provider: std::sync::OnceLock<Option<BaseDirs>>,
    /// Lazily resolved home directory from the provider.
    home_cell: std::sync::OnceLock<Option<PathBuf>>,
    /// Captured `XDG_RUNTIME_DIR` (Linux `Execution` input).
    runtime_dir: Option<PathBuf>,
    /// Captured `TMPDIR` (macOS user tier; Linux site sysvar).
    tmpdir: Option<PathBuf>,
    /// Captured `TEMP`, then `TMP` (Windows `Temporary` inputs).
    temp: Option<PathBuf>,
    /// Captured `SystemRoot` (Windows site temp input).
    system_root: Option<PathBuf>,
    /// Raw `XDG_CONFIG_DIRS` / `XDG_DATA_DIRS` list values.
    config_dirs_raw: Option<OsString>,
    data_dirs_raw: Option<OsString>,
}

impl PlatformSnapshot {
    fn provider(&self) -> Option<&BaseDirs> {
        self.provider
            .get_or_init(|| {
                #[cfg(test)]
                PROVIDER_COUNT
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                BaseDirs::new()
            })
            .as_ref()
    }

    fn home(&self) -> Option<&PathBuf> {
        self.home_cell
            .get_or_init(|| {
                self.provider().map(|dirs| dirs.home_dir().to_path_buf())
            })
            .as_ref()
    }

    fn capture_env() -> Self {
        #[cfg(test)]
        CAPTURE_COUNT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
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
            provider: std::sync::OnceLock::new(),
            home_cell: std::sync::OnceLock::new(),
            runtime_dir: read("XDG_RUNTIME_DIR"),
            tmpdir: read("TMPDIR"),
            // First ABSOLUTE of TEMP, TMP: a relative TEMP must
            // not shadow an absolute TMP.
            temp: [read("TEMP"), read("TMP")]
                .into_iter()
                .flatten()
                .find(|path| path.is_absolute()),
            system_root: read("SystemRoot"),
            config_dirs_raw: std::env::var_os("XDG_CONFIG_DIRS"),
            data_dirs_raw: std::env::var_os("XDG_DATA_DIRS"),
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
        // Ephemeral classes derive from captured sysvars, never
        // from the user provider: Linux `Execution` from
        // `XDG_RUNTIME_DIR` only (Linux `Temporary` has no
        // user-tier form — `TMPDIR` is its site sysvar); macOS
        // both from the per-user `TMPDIR`; Windows `Temporary`
        // from `TEMP`/`TMP` and `Execution` nowhere.
        match class {
            DirectoryClass::Execution => {
                let candidate = if cfg!(target_os = "linux") {
                    self.runtime_dir.as_ref()
                } else if cfg!(target_os = "macos") {
                    self.tmpdir.as_ref()
                } else {
                    None
                };
                return match candidate.filter(|path| path.is_absolute()) {
                    Some(path) => {
                        (Some(path.clone()), Provenance::SysvarUserDirectory)
                    },
                    None => (None, Provenance::DefaultUserDirectory),
                };
            },
            DirectoryClass::Temporary => {
                let candidate = if cfg!(target_os = "macos") {
                    self.tmpdir.as_ref()
                } else if cfg!(windows) {
                    self.temp.as_ref()
                } else {
                    None
                };
                return match candidate.filter(|path| path.is_absolute()) {
                    Some(path) => {
                        (Some(path.clone()), Provenance::SysvarUserDirectory)
                    },
                    None => (None, Provenance::DefaultUserDirectory),
                };
            },
            DirectoryClass::Configuration
            | DirectoryClass::State
            | DirectoryClass::Cache
            | DirectoryClass::Data => {},
        }
        if cfg!(target_os = "linux") {
            let index = match class {
                DirectoryClass::Configuration => 0,
                DirectoryClass::State => 1,
                DirectoryClass::Cache => 2,
                DirectoryClass::Data => 3,
                DirectoryClass::Temporary | DirectoryClass::Execution => {
                    unreachable!("ephemeral classes handled above")
                },
            };
            if let Some(candidate) = &self.xdg[index]
                && candidate.is_absolute()
            {
                return (
                    Some(candidate.clone()),
                    Provenance::SysvarUserDirectory,
                );
            }
            let default = self.home().map(|home| match class {
                DirectoryClass::Configuration => home.join(".config"),
                DirectoryClass::State => home.join(".local/state"),
                DirectoryClass::Cache => home.join(".cache"),
                DirectoryClass::Data => home.join(".local/share"),
                DirectoryClass::Temporary | DirectoryClass::Execution => {
                    unreachable!("ephemeral classes handled above")
                },
            });
            return (default, Provenance::DefaultUserDirectory);
        }
        (provider_default, Provenance::DefaultUserDirectory)
    }

    /// Derives the site-tier base and provenance from the snapshot.
    ///
    /// Hand-derived per platform; the only lookup-flavored input
    /// is the Windows `ProgramData` known folder (live mode),
    /// distinct from the `directories` user provider.
    fn site_base(
        &self,
        class: DirectoryClass,
    ) -> (Option<PathBuf>, Provenance) {
        if cfg!(target_os = "linux") {
            return match class {
                DirectoryClass::Configuration => match self
                    .config_dirs_raw
                    .as_ref()
                    .and_then(first_valid_list_entry)
                {
                    Some(base) => {
                        (Some(base), Provenance::SysvarSiteDirectory)
                    },
                    None => (
                        Some(PathBuf::from("/etc/xdg")),
                        Provenance::DefaultSiteDirectory,
                    ),
                },
                DirectoryClass::Data => match self
                    .data_dirs_raw
                    .as_ref()
                    .and_then(first_valid_list_entry)
                {
                    Some(base) => {
                        (Some(base), Provenance::SysvarSiteDirectory)
                    },
                    None => (
                        Some(PathBuf::from("/usr/local/share")),
                        Provenance::DefaultSiteDirectory,
                    ),
                },
                DirectoryClass::State => (
                    Some(PathBuf::from("/var/lib")),
                    Provenance::DefaultSiteDirectory,
                ),
                DirectoryClass::Cache => (
                    Some(PathBuf::from("/var/cache")),
                    Provenance::DefaultSiteDirectory,
                ),
                DirectoryClass::Temporary => {
                    match self.tmpdir.as_ref().filter(|p| p.is_absolute()) {
                        Some(base) => (
                            Some(base.clone()),
                            Provenance::SysvarSiteDirectory,
                        ),
                        None => (
                            Some(PathBuf::from("/tmp")),
                            Provenance::DefaultSiteDirectory,
                        ),
                    }
                },
                DirectoryClass::Execution => {
                    (None, Provenance::DefaultSiteDirectory)
                },
            };
        }
        if cfg!(target_os = "macos") {
            let base = match class {
                DirectoryClass::Configuration
                | DirectoryClass::Data
                | DirectoryClass::State => {
                    PathBuf::from("/Library/Application Support")
                },
                DirectoryClass::Cache => PathBuf::from("/Library/Caches"),
                DirectoryClass::Temporary => PathBuf::from("/tmp"),
                DirectoryClass::Execution => {
                    return (None, Provenance::DefaultSiteDirectory);
                },
            };
            return (Some(base), Provenance::DefaultSiteDirectory);
        }
        if cfg!(windows) {
            return match class {
                DirectoryClass::Configuration
                | DirectoryClass::Data
                | DirectoryClass::State
                | DirectoryClass::Cache => match windows_program_data() {
                    Some(base) => {
                        (Some(base), Provenance::DefaultSiteDirectory)
                    },
                    None => (None, Provenance::DefaultSiteDirectory),
                },
                DirectoryClass::Temporary => {
                    match self.system_root.as_ref().filter(|p| p.is_absolute())
                    {
                        Some(root) => (
                            Some(root.join("Temp")),
                            Provenance::SysvarSiteDirectory,
                        ),
                        None => (None, Provenance::DefaultSiteDirectory),
                    }
                },
                DirectoryClass::Execution => {
                    (None, Provenance::DefaultSiteDirectory)
                },
            };
        }
        (None, Provenance::DefaultSiteDirectory)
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
/// captured platform base. Resolution falls through from the
/// user tier to the site tier (see
/// [`Provenance::SysvarSiteDirectory`]); callers needing site
/// omission use a `Resolver` chain without a `SiteDirectory`
/// entry.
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
/// non-absolute required user-tier inputs fall through to the
/// site tier (snapshot sysvars, else platform constants where
/// they exist), and Windows derivation may diverge from known
/// folders.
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
        // Ephemeral user tier: Execution from the snapshot
        // runtime key; Temporary has no Linux user-tier form.
        match class {
            DirectoryClass::Execution => {
                return match read("XDG_RUNTIME_DIR")
                    .filter(|path| path.is_absolute())
                {
                    Some(base) => {
                        (Some(base), Provenance::SysvarUserDirectory)
                    },
                    None => (None, Provenance::DefaultUserDirectory),
                };
            },
            DirectoryClass::Temporary => {
                return (None, Provenance::DefaultUserDirectory);
            },
            DirectoryClass::Configuration
            | DirectoryClass::State
            | DirectoryClass::Cache
            | DirectoryClass::Data => {},
        }
        let xdg_name = match class {
            DirectoryClass::Configuration => "XDG_CONFIG_HOME",
            DirectoryClass::State => "XDG_STATE_HOME",
            DirectoryClass::Cache => "XDG_CACHE_HOME",
            DirectoryClass::Data => "XDG_DATA_HOME",
            DirectoryClass::Temporary | DirectoryClass::Execution => {
                unreachable!("ephemeral classes handled above")
            },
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
            DirectoryClass::Temporary | DirectoryClass::Execution => {
                unreachable!("ephemeral classes handled above")
            },
        });
        return (default, Provenance::DefaultUserDirectory);
    }
    if cfg!(target_os = "macos") {
        // Ephemeral classes derive from the per-user TMPDIR.
        match class {
            DirectoryClass::Temporary | DirectoryClass::Execution => {
                return match read("TMPDIR").filter(|path| path.is_absolute()) {
                    Some(base) => {
                        (Some(base), Provenance::SysvarUserDirectory)
                    },
                    None => (None, Provenance::DefaultUserDirectory),
                };
            },
            DirectoryClass::Configuration
            | DirectoryClass::State
            | DirectoryClass::Cache
            | DirectoryClass::Data => {},
        }
        let default = read("HOME").map(|home| match class {
            DirectoryClass::Configuration
            | DirectoryClass::Data
            | DirectoryClass::State => {
                home.join("Library").join("Application Support")
            },
            DirectoryClass::Cache => home.join("Library").join("Caches"),
            DirectoryClass::Temporary | DirectoryClass::Execution => {
                unreachable!("ephemeral classes handled above")
            },
        });
        return (default, Provenance::DefaultUserDirectory);
    }
    if cfg!(windows) {
        match class {
            DirectoryClass::Temporary => {
                // First absolute wins: a relative TEMP must not
                // shadow an absolute TMP.
                return match [read("TEMP"), read("TMP")]
                    .into_iter()
                    .flatten()
                    .find(|path| path.is_absolute())
                {
                    Some(base) => {
                        (Some(base), Provenance::SysvarUserDirectory)
                    },
                    None => (None, Provenance::DefaultUserDirectory),
                };
            },
            DirectoryClass::Execution => {
                return (None, Provenance::DefaultUserDirectory);
            },
            DirectoryClass::Configuration
            | DirectoryClass::State
            | DirectoryClass::Cache
            | DirectoryClass::Data => {},
        }
        let default = match class {
            DirectoryClass::Configuration | DirectoryClass::Data => {
                read("APPDATA")
            },
            DirectoryClass::Cache | DirectoryClass::State => {
                read("LOCALAPPDATA")
            },
            DirectoryClass::Temporary | DirectoryClass::Execution => {
                unreachable!("ephemeral classes handled above")
            },
        };
        return (default, Provenance::DefaultUserDirectory);
    }
    (None, Provenance::DefaultUserDirectory)
}

/// Hand-derives a site base from supplied environment values.
///
/// Mirrors the live site table over snapshot keys only; absent
/// or invalid Windows keys leave the site tier absent (Windows
/// site bases are input-derived, never constants).
fn supplied_site_base(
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
        return match class {
            DirectoryClass::Configuration => match environment
                .get("XDG_CONFIG_DIRS")
                .and_then(first_valid_list_entry)
            {
                Some(base) => (Some(base), Provenance::SysvarSiteDirectory),
                None => (
                    Some(PathBuf::from("/etc/xdg")),
                    Provenance::DefaultSiteDirectory,
                ),
            },
            DirectoryClass::Data => match environment
                .get("XDG_DATA_DIRS")
                .and_then(first_valid_list_entry)
            {
                Some(base) => (Some(base), Provenance::SysvarSiteDirectory),
                None => (
                    Some(PathBuf::from("/usr/local/share")),
                    Provenance::DefaultSiteDirectory,
                ),
            },
            DirectoryClass::State => (
                Some(PathBuf::from("/var/lib")),
                Provenance::DefaultSiteDirectory,
            ),
            DirectoryClass::Cache => (
                Some(PathBuf::from("/var/cache")),
                Provenance::DefaultSiteDirectory,
            ),
            DirectoryClass::Temporary => {
                match read("TMPDIR").filter(|path| path.is_absolute()) {
                    Some(base) => {
                        (Some(base), Provenance::SysvarSiteDirectory)
                    },
                    None => (
                        Some(PathBuf::from("/tmp")),
                        Provenance::DefaultSiteDirectory,
                    ),
                }
            },
            DirectoryClass::Execution => {
                (None, Provenance::DefaultSiteDirectory)
            },
        };
    }
    if cfg!(target_os = "macos") {
        let base = match class {
            DirectoryClass::Configuration
            | DirectoryClass::Data
            | DirectoryClass::State => {
                PathBuf::from("/Library/Application Support")
            },
            DirectoryClass::Cache => PathBuf::from("/Library/Caches"),
            DirectoryClass::Temporary => PathBuf::from("/tmp"),
            DirectoryClass::Execution => {
                return (None, Provenance::DefaultSiteDirectory);
            },
        };
        return (Some(base), Provenance::DefaultSiteDirectory);
    }
    if cfg!(windows) {
        return match class {
            DirectoryClass::Configuration
            | DirectoryClass::Data
            | DirectoryClass::State
            | DirectoryClass::Cache => {
                match read("ProgramData").filter(|p| p.is_absolute()) {
                    Some(base) => {
                        (Some(base), Provenance::SysvarSiteDirectory)
                    },
                    None => (None, Provenance::DefaultSiteDirectory),
                }
            },
            DirectoryClass::Temporary => {
                match read("SystemRoot").filter(|p| p.is_absolute()) {
                    Some(root) => (
                        Some(root.join("Temp")),
                        Provenance::SysvarSiteDirectory,
                    ),
                    None => (None, Provenance::DefaultSiteDirectory),
                }
            },
            DirectoryClass::Execution => {
                (None, Provenance::DefaultSiteDirectory)
            },
        };
    }
    (None, Provenance::DefaultSiteDirectory)
}

/// First valid absolute entry of an XDG-style `:`-separated list.
///
/// Empty and relative elements are skipped (never taken to mean
/// the ambient working directory); no valid entry yields `None`.
#[cfg(unix)]
fn first_valid_list_entry(raw: &OsString) -> Option<PathBuf> {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    raw.as_bytes()
        .split(|byte| *byte == b':')
        .map(|part| PathBuf::from(OsString::from_vec(part.to_vec())))
        .find(|candidate| candidate.is_absolute())
}

#[cfg(not(unix))]
fn first_valid_list_entry(_raw: &OsString) -> Option<PathBuf> {
    // XDG lists are read only on Linux (a Unix target); this
    // stub keeps non-Unix builds compiling.
    None
}

/// Live Windows `ProgramData` known-folder base via the OS
/// known-folder lookup (distinct from the `directories` user
/// provider). `None` when the lookup fails, which leaves the
/// Windows site rows absent.
#[cfg(windows)]
fn windows_program_data() -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_ProgramData, SHGetKnownFolderPath,
    };
    // SAFETY: FOLDERID_ProgramData is a valid GUID reference
    // and the token handle is null (current user/machine scope
    // per the API contract for this folder). The API allocates
    // the returned PWSTR with CoTaskMemAlloc and ownership
    // passes to the caller on BOTH success and failure, so a
    // non-null output is freed exactly once with CoTaskMemFree.
    // The output is dereferenced only on S_OK; the copy
    // preserves native wide units (OsString from wide) without
    // requiring Unicode conversion.
    unsafe {
        let mut path_ptr: *mut u16 = std::ptr::null_mut();
        let result = SHGetKnownFolderPath(
            &FOLDERID_ProgramData,
            0,
            std::ptr::null_mut(),
            &mut path_ptr,
        );
        let copied = if result == 0 && !path_ptr.is_null() {
            let mut length = 0_usize;
            while *path_ptr.add(length) != 0 {
                length += 1;
            }
            let words = std::slice::from_raw_parts(path_ptr, length);
            let value = <std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(words);
            Some(PathBuf::from(value))
        } else {
            None
        };
        if !path_ptr.is_null() {
            CoTaskMemFree(path_ptr.cast());
        }
        copied
    }
}

#[cfg(not(windows))]
fn windows_program_data() -> Option<PathBuf> {
    None
}

/// Which platform tier a root derivation targets.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PlatformTier {
    /// Per-user platform tier.
    User,
    /// Site-wide platform tier.
    Site,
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
    platform_root_tiered(
        application,
        class,
        distinct_directory_classes,
        environment,
        &[PlatformTier::User, PlatformTier::Site],
        &PlatformCapture::new(),
    )
}

/// User-tier-only platform root (chain `UserDirectory` entry).
pub(crate) fn platform_user_root(
    application: &str,
    class: DirectoryClass,
    distinct_directory_classes: bool,
    environment: Option<&Environment>,
    capture: &PlatformCapture,
) -> Result<ResolvedRoot, ResolutionError> {
    platform_root_tiered(
        application,
        class,
        distinct_directory_classes,
        environment,
        &[PlatformTier::User],
        capture,
    )
}

/// Site-tier-only platform root (chain `SiteDirectory` entry).
pub(crate) fn platform_site_root(
    application: &str,
    class: DirectoryClass,
    distinct_directory_classes: bool,
    environment: Option<&Environment>,
    capture: &PlatformCapture,
) -> Result<ResolvedRoot, ResolutionError> {
    platform_root_tiered(
        application,
        class,
        distinct_directory_classes,
        environment,
        &[PlatformTier::Site],
        capture,
    )
}

/// Resolves through the given platform tiers in order; the first
/// tier producing a valid absolute base wins.
fn platform_root_tiered(
    application: &str,
    class: DirectoryClass,
    distinct_directory_classes: bool,
    environment: Option<&Environment>,
    tiers: &[PlatformTier],
    capture: &PlatformCapture,
) -> Result<ResolvedRoot, ResolutionError> {
    validate_token(application)?;
    let tier_base = |tier: PlatformTier| -> (Option<PathBuf>, Provenance) {
        if let Some(supplied) = environment {
            match tier {
                PlatformTier::User => supplied_base(supplied, class),
                PlatformTier::Site => supplied_site_base(supplied, class),
            }
        } else {
            let snapshot = capture.snapshot();
            match tier {
                PlatformTier::User => {
                    // The provider is consulted only where the
                    // derivation needs it: ephemeral classes derive
                    // from captured sysvars, and on Linux the XDG
                    // override or the home-derived fallback inside
                    // `base` decides without it.
                    let needs_provider = !matches!(
                        class,
                        DirectoryClass::Temporary | DirectoryClass::Execution
                    ) && !cfg!(target_os = "linux");
                    let provider_default = if needs_provider {
                        snapshot.provider().and_then(|dirs| match class {
                            DirectoryClass::Configuration => {
                                Some(dirs.config_dir().to_path_buf())
                            },
                            DirectoryClass::State => dirs
                                .state_dir()
                                .map(|path| path.to_path_buf())
                                .or_else(|| state_base_fallback(dirs)),
                            DirectoryClass::Cache => {
                                Some(dirs.cache_dir().to_path_buf())
                            },
                            DirectoryClass::Data => {
                                Some(dirs.data_dir().to_path_buf())
                            },
                            DirectoryClass::Temporary
                            | DirectoryClass::Execution => None,
                        })
                    } else {
                        None
                    };
                    snapshot.base(class, provider_default)
                },
                PlatformTier::Site => snapshot.site_base(class),
            }
        }
    };
    for tier in tiers {
        let (base, provenance) = tier_base(*tier);
        // A relative captured home or provider base must never
        // propagate as a relative platform root; such a tier is
        // unavailable and the next tier (if any) decides.
        if let Some(base) = base.filter(|base| base.is_absolute()) {
            let mut path = base.join(application);
            if distinct_directory_classes
                && cfg!(any(windows, target_os = "macos"))
            {
                path = path.join(class.segment());
            }
            return Ok(ResolvedRoot { path, provenance });
        }
    }
    Err(ResolutionError::Unavailable(class))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static SERIAL: Mutex<()> = Mutex::new(());

    fn reset_counts() -> (usize, usize) {
        (
            CAPTURE_COUNT.swap(0, std::sync::atomic::Ordering::SeqCst),
            PROVIDER_COUNT.swap(0, std::sync::atomic::Ordering::SeqCst),
        )
    }

    fn counts() -> (usize, usize) {
        (
            CAPTURE_COUNT.load(std::sync::atomic::Ordering::SeqCst),
            PROVIDER_COUNT.load(std::sync::atomic::Ordering::SeqCst),
        )
    }

    /// One lazy capture serves every reached tier: repeated
    /// user/site derivations over one capture construct the
    /// snapshot once and the user provider at most once.
    #[test]
    fn capture_is_shared_and_lazy() {
        let _guard = SERIAL.lock().expect("serial");
        reset_counts();
        let capture = PlatformCapture::new();
        assert_eq!(counts(), (0, 0), "no capture before first reach");
        let _ = platform_site_root(
            "fixture-app",
            DirectoryClass::State,
            false,
            None,
            &capture,
        );
        let _ = platform_site_root(
            "fixture-app",
            DirectoryClass::Cache,
            false,
            None,
            &capture,
        );
        assert_eq!(
            counts(),
            (1, 0),
            "site-only reaches capture env once, provider never"
        );
        let _ = platform_user_root(
            "fixture-app",
            DirectoryClass::State,
            false,
            None,
            &capture,
        );
        assert_eq!(
            counts(),
            (1, 1),
            "user reach reuses capture, constructs provider once"
        );
    }

    /// Resolver-path control: a site-only chain never constructs
    /// the user provider, and one whole-family resolve shares a
    /// single capture across every gap fill.
    #[test]
    fn resolver_shares_one_lazy_capture() {
        let _guard = SERIAL.lock().expect("serial");
        reset_counts();
        let site_only = crate::Resolver::new("fixture-app")
            .expect("resolver")
            .assign_resolver_entries(vec![crate::ResolverEntry::new(
                crate::EntrySource::SiteDirectory,
            )]);
        let _ = site_only.resolve(DirectoryClass::State, None, None);
        assert_eq!(
            counts(),
            (1, 0),
            "site-only Resolver path captures once, provider never"
        );

        reset_counts();
        let family = crate::Resolver::new("fixture-app").expect("resolver");
        let _ = family
            .resolve_partially_explicit(&crate::PartialRoots::default(), None);
        let (captures, providers) = counts();
        assert_eq!(captures, 1, "family gaps share one capture");
        assert!(providers <= 1, "provider constructed at most once");
    }

    /// Ephemeral user reaches derive from captured sysvars and
    /// never construct the user provider, whether or not the
    /// sysvar resolves.
    #[test]
    fn ephemeral_user_reach_never_constructs_provider() {
        let _guard = SERIAL.lock().expect("serial");
        reset_counts();
        let user_only = crate::Resolver::new("fixture-app")
            .expect("resolver")
            .assign_resolver_entries(vec![crate::ResolverEntry::new(
                crate::EntrySource::UserDirectory,
            )]);
        let _ = user_only.resolve(DirectoryClass::Execution, None, None);
        let _ = user_only.resolve(DirectoryClass::Temporary, None, None);
        assert_eq!(
            PROVIDER_COUNT.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "ephemeral user reaches never construct the provider"
        );
    }
}
