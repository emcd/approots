//! Sequential resolution-chain execution for `Resolver`.

use std::ffi::OsString;
use std::path::Path;

use crate::EnvShape;
use crate::Resolver;
use crate::local::local_root;
use crate::types::{
    AbsenceAction, DirectoryClass, EntrySource, ResolutionError, ResolvedRoot,
    Terminus,
};

impl Resolver {
    /// Sequentially evaluates the assigned chain for one class.
    ///
    /// `captured` holds this resolve's declared values (already
    /// read and declaration-checked by the capture phase; values
    /// validate here, only when their entry is reached).
    /// `args_already_validated` is set by family resolution,
    /// which validates discoverer arguments once in its phase
    /// order; single resolves validate at the first trigger
    /// (winning appvar candidate, reached discovery, produced
    /// platform root) — explicit wins never trigger.
    pub(crate) fn execute_chain(
        &self,
        class: DirectoryClass,
        explicit: Option<&Path>,
        origin: Option<&Path>,
        captured: &[(DirectoryClass, EnvShape, Option<OsString>)],
        args_already_validated: bool,
        capture: &crate::platform::PlatformCapture,
    ) -> Result<ResolvedRoot, ResolutionError> {
        let mut args_validated = args_already_validated;
        for entry in &self.entries {
            match entry.source {
                EntrySource::ExplicitDirectory => {
                    if let Some(explicit) = explicit {
                        return self.resolve_explicit(explicit, origin);
                    }
                    if entry.absence == AbsenceAction::Fail {
                        return Err(ResolutionError::MissingEntry {
                            source: entry.source,
                        });
                    }
                },
                EntrySource::AppvarDirectory => {
                    if let Some(root) = self.build_env_entry(
                        class,
                        EnvShape::Directory,
                        origin,
                        captured,
                    )? {
                        if !args_validated {
                            self.validate_arguments()?;
                        }
                        return Ok(root);
                    }
                    if entry.absence == AbsenceAction::Fail {
                        return Err(ResolutionError::MissingEntry {
                            source: entry.source,
                        });
                    }
                },
                EntrySource::AppvarBase => {
                    if let Some(root) = self.build_env_entry(
                        class,
                        EnvShape::Base,
                        origin,
                        captured,
                    )? {
                        if !args_validated {
                            self.validate_arguments()?;
                        }
                        return Ok(root);
                    }
                    if entry.absence == AbsenceAction::Fail {
                        return Err(ResolutionError::MissingEntry {
                            source: entry.source,
                        });
                    }
                },
                EntrySource::Discovery => {
                    if !args_validated {
                        self.validate_arguments()?;
                        args_validated = true;
                    }
                    if let Some(base) = self.run_discovery(origin)? {
                        return local_root(
                            &ResolvedRoot {
                                path: base.path,
                                provenance: base.provenance,
                            },
                            class,
                            &self.application,
                            &self.structure,
                        );
                    }
                    if entry.absence == AbsenceAction::Fail {
                        return Err(ResolutionError::MissingEntry {
                            source: entry.source,
                        });
                    }
                },
                EntrySource::UserDirectory => {
                    match crate::platform::platform_user_root(
                        &self.application,
                        class,
                        self.distinct_directory_classes,
                        self.environment.as_ref(),
                        capture,
                    ) {
                        Ok(root) => {
                            if !args_validated {
                                self.validate_arguments()?;
                            }
                            return Ok(root);
                        },
                        Err(ResolutionError::Unavailable(_)) => {
                            if entry.absence == AbsenceAction::Fail {
                                return Err(ResolutionError::MissingEntry {
                                    source: entry.source,
                                });
                            }
                        },
                        Err(error) => return Err(error),
                    }
                },
                EntrySource::SiteDirectory => {
                    match crate::platform::platform_site_root(
                        &self.application,
                        class,
                        self.distinct_directory_classes,
                        self.environment.as_ref(),
                        capture,
                    ) {
                        Ok(root) => {
                            if !args_validated {
                                self.validate_arguments()?;
                            }
                            return Ok(root);
                        },
                        Err(ResolutionError::Unavailable(_)) => {
                            if entry.absence == AbsenceAction::Fail {
                                return Err(ResolutionError::MissingEntry {
                                    source: entry.source,
                                });
                            }
                        },
                        Err(error) => return Err(error),
                    }
                },
            }
        }
        match &self.terminus {
            Terminus::Absent => Err(ResolutionError::Unavailable(class)),
            Terminus::Present(root) => {
                crate::types::validate_root_shape(&root.path)?;
                Ok(root.clone())
            },
        }
    }
}
