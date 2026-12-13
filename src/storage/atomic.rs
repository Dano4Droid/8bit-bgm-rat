//! Atomic replacement: the whole payload goes to `<path>.tmp` and only a successful
//! rename makes it visible, so a failure leaves the previous file byte-identical.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Replace `path` with `bytes`, never exposing a partial file.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = sibling_temp_path(path);
    if let Err(source) = fs::write(&temporary, bytes) {
        // Best effort: a directory at the temporary path cannot be removed, and that is
        // the only thing we are allowed to report through `source`.
        let _ = fs::remove_file(&temporary);
        return Err(source);
    }
    if let Err(source) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(source);
    }
    Ok(())
}

/// `<path>.tmp` by appending rather than replacing the extension.
fn sibling_temp_path(path: &Path) -> PathBuf {
    let mut temporary: OsString = path.as_os_str().to_owned();
    temporary.push(".tmp");
    PathBuf::from(temporary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_path_appends_rather_than_replaces_the_extension() {
        assert_eq!(
            sibling_temp_path(Path::new("song.bgmrat")),
            PathBuf::from("song.bgmrat.tmp")
        );
        assert_eq!(
            sibling_temp_path(Path::new(".bgmrat-settings")),
            PathBuf::from(".bgmrat-settings.tmp")
        );
    }
}
