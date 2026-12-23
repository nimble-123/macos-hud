//! What the terminal UI and the macOS app show alike: which rows, which
//! status, which numbers (ADR 0013).
//!
//! Only rules live here. Texts, colours, keys and layout belong to the
//! presentation crates, so nothing here knows a UI library or a message.
#![warn(missing_docs)]

pub mod bulk;
pub mod calendar;
pub mod format;
mod language;
pub mod log;
pub mod overview;
pub mod repos;
mod status;

pub use language::Language;
pub use status::Status;

use hud_domain::update::{InstallTarget, PackageKind, SourceId, Version};

/// The version `target` installs when it is hud's own Homebrew `formula`,
/// also when it is named with its tap.
#[must_use]
pub fn own_update<'t>(target: &'t InstallTarget, formula: &str) -> Option<&'t Version> {
    let InstallTarget::Package(candidate) = target else {
        return None;
    };
    let name = candidate.name.as_str().rsplit('/').next();
    let is_own = candidate.source == SourceId::Homebrew
        && candidate.kind == PackageKind::Formula
        && name == Some(formula);
    is_own.then_some(&candidate.latest)
}

/// Moves an index up (`-1`) or down (`1`), wrapping around at both ends. An
/// empty list keeps it at 0.
#[must_use]
pub fn wrap_step(index: usize, step: isize, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    (index.cast_signed() + step)
        .rem_euclid(count.cast_signed())
        .cast_unsigned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_step_goes_from_last_to_first_and_back() {
        assert_eq!(wrap_step(2, 1, 3), 0);
        assert_eq!(wrap_step(0, -1, 3), 2);
        assert_eq!(wrap_step(1, 1, 3), 2);
    }

    #[test]
    fn wrap_step_on_an_empty_list_stays_at_zero() {
        assert_eq!(wrap_step(0, 1, 0), 0);
        assert_eq!(wrap_step(0, -1, 0), 0);
    }
}
