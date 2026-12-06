//! JEI's own files in the game's `config/jei/` folder: bookmarks, hidden items, options. Sunrise hands mods the
//! folder's path (`config_dir`); Horizon gives each mod its own config files through `ConfigHost::config_files`.

use mod_api::*;

/// The file's bytes; None when it is not there or cannot be read.
pub(crate) fn read(host: &dyn Host, file: &str) -> Option<Vec<u8>> {
    let path = ConfigPath::new(file).ok()?;
    host.config_files().read(&path).ok()
}

/// Replaces the file's bytes, making its folder when missing.
pub(crate) fn write(host: &dyn Host, file: &str, bytes: &[u8]) -> Result<(), String> {
    let path = ConfigPath::new(file).map_err(|e| format!("{e:?}"))?;
    host.config_files().write(&path, bytes).map_err(|e| format!("{e:?}"))
}
