//! Caller-supplied environment values for resolution inputs.
//!
//! An `Environment` is authoritative for the inputs it governs
//! (platform derivation and declared-variable capture): a name
//! absent from it reads as unset even when the live process sets
//! it. It never feeds subprocess environments. Names match
//! exactly and case-sensitively on every platform; values
//! preserve native bytes.

use std::collections::BTreeMap;
use std::ffi::OsString;

/// Explicit environment values supplied to resolution.
///
/// Construct with [`Environment::empty`] or
/// [`Environment::from_process`], tweak with
/// [`Environment::with`] / [`Environment::without`], and assign
/// via `Resolver::assign_environment` or
/// `platform_root_with_environment`. Unset (absent name), empty
/// (zero-length value), and set states remain distinguishable.
#[derive(Clone, PartialEq, Eq)]
pub struct Environment {
    values: BTreeMap<String, OsString>,
}

impl Environment {
    /// An environment with no variable set.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            values: BTreeMap::new(),
        }
    }

    /// A copy of the process environment captured now.
    ///
    /// Names that are not valid UTF-8 are skipped (they cannot be
    /// represented as `String` keys); values under valid names
    /// preserve their native bytes. The copy is independent of
    /// later process-environment changes.
    #[must_use]
    pub fn from_process() -> Self {
        Self {
            values: std::env::vars_os()
                .filter_map(|(name, value)| {
                    name.into_string().ok().map(|name| (name, value))
                })
                .collect(),
        }
    }

    /// Sets `name` to `value`, consuming and returning the
    /// environment so tweaks compose as data.
    #[must_use]
    pub fn with(
        mut self,
        name: impl Into<String>,
        value: impl Into<OsString>,
    ) -> Self {
        self.values.insert(name.into(), value.into());
        self
    }

    /// Removes `name` (exact match), consuming and returning the
    /// environment.
    #[must_use]
    pub fn without(mut self, name: impl AsRef<str>) -> Self {
        self.values.remove(name.as_ref());
        self
    }

    /// Returns the value for `name` (exact match), when set.
    #[must_use]
    pub(crate) fn get(&self, name: &str) -> Option<&OsString> {
        self.values.get(name)
    }
}

impl Default for Environment {
    fn default() -> Self {
        Self::empty()
    }
}

impl std::fmt::Debug for Environment {
    /// Redacted: names may print, values never do (a from-process
    /// copy inevitably holds credentials).
    fn fmt(
        &self,
        formatter: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        formatter
            .debug_struct("Environment")
            .field("names", &self.values.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}
