//! The public recovery-password API.
//!
//! The key material and sidecar live in `key_store`; these functions expose
//! setting, checking and clearing the installation recovery password to the
//! interface and headless commands.

use crate::{ProjectError, key_store};

/// Whether this installation has a recovery password set.
///
/// The recovery slot is added to every ordinary save when this returns true;
/// shared copies keep only their own password slot.
#[must_use]
pub fn recovery_password_is_set() -> bool {
    key_store::has_recovery().unwrap_or(false)
}

/// Sets the installation's recovery password.
///
/// Only the Argon2id-derived wrapping key and its salt are stored beside the
/// installation key, never the password itself. Files written after this call
/// carry both the device-key slot and a recovery password slot, so they still
/// open on another installation with this password.
///
/// # Errors
///
/// Returns [`ProjectError`] when the password is shorter than eight
/// characters, cannot be derived, or the configuration folder is not writable.
pub fn set_recovery_password(password: &str) -> Result<(), ProjectError> {
    key_store::set_recovery_password(password).map_err(ProjectError::Archive)
}

/// Forgets the installation's recovery password.
///
/// Saving rewrites the current file with only the device-key slot; existing
/// files keep any recovery slot they already carry until they are saved again.
///
/// # Errors
///
/// Returns [`ProjectError`] when the configuration file cannot be removed.
pub fn clear_recovery_password() -> Result<(), ProjectError> {
    key_store::clear_recovery_password().map_err(ProjectError::Archive)
}
