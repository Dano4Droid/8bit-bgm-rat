//! SFX saved-file rename and delete lifecycle on the service seam.

use super::super::error::SfxError;
use super::super::storage;
use super::{SfxService, validate_sfx_name};

impl SfxService {
    /// Rename the active bound saved file; an untitled SFX is refused with
    /// the `save first` status text.
    pub fn rename_active(&mut self, new_name: &str, overwrite: bool) -> Result<(), SfxError> {
        let Some(old) = self.filename.clone() else {
            return Err(SfxError::InvalidName {
                message: "save first".to_owned(),
            });
        };
        self.rename(&old, new_name, overwrite).map(|_| ())
    }

    /// Move saved file `name` to `new_name`, rebinding the active binding when
    /// that file is the active one. Document content, dirty state and history
    /// stay untouched; only the name binding follows.
    pub fn rename(
        &mut self,
        name: &str,
        new_name: &str,
        overwrite: bool,
    ) -> Result<bool, SfxError> {
        let was_active = self.is_bound(name);
        if !was_active && self.is_bound(new_name) {
            return Err(SfxError::Conflict {
                message: format!(
                    "cannot rename SFX \"{name}\" onto \"{new_name}\": it is the active SFX"
                ),
            });
        }
        let changed = storage::rename_sfx(&self.workspace, name, new_name, overwrite)?;
        if was_active && changed {
            self.filename = Some(new_name.to_owned());
            self.history.close_typing_group();
        }
        Ok(was_active)
    }

    /// Delete saved file `name` after confirmation. Deleting the active saved
    /// file clears its binding and saved marker while keeping the content open
    /// as an untitled dirty SFX; deleting another file leaves active state
    /// alone.
    pub fn delete(&mut self, name: &str, confirmed: bool) -> Result<(), SfxError> {
        validate_sfx_name(name)?;
        if !confirmed {
            return Err(SfxError::ConfirmationNeeded {
                message: format!("deleting SFX \"{name}\" requires confirmation"),
            });
        }
        let was_active = self.is_bound(name);
        storage::delete_sfx(&self.workspace, name)?;
        if was_active {
            self.filename = None;
            self.saved = None;
            self.dirty = true;
            self.history.close_typing_group();
        }
        Ok(())
    }

    fn is_bound(&self, name: &str) -> bool {
        self.filename
            .as_deref()
            .is_some_and(|bound| bound.eq_ignore_ascii_case(name))
    }
}
