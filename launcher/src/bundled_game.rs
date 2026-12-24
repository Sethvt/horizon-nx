//! The Ely.by game build shipped beside the launcher: `horizon-client.exe` (`horizon-client` off
//! Windows) in the launcher's own folder, put there by the setup ([`crate::installer`]) or by hand.
//!
//! The official game builds use Microsoft's session servers, so an Ely.by player shows up as
//! `Player#####` with them. When a bundled build is there, the launcher imports it on the game
//! files of an installed release or Nightly and plays it ([`import`]), at every start and after
//! every install, so a Nightly the launcher installs never takes its place.
use crate::backend;
use crate::build_import;
use std::path::PathBuf;

/// The bundled game program's file name.
pub const FILE: &str = if cfg!(windows) {
    "horizon-client.exe"
} else {
    "horizon-client"
};

/// The bundled game program, when there is one beside the launcher.
pub fn path() -> Option<PathBuf> {
    let path = backend::exe_path().parent()?.join(FILE);
    path.is_file().then_some(path)
}

/// A bundled build that can't be imported yet: no release or Nightly is installed for its game
/// files. The launcher installs the newest one first.
pub fn waiting_for_base(installed: &[String]) -> bool {
    path().is_some() && !build_import::has_base(installed)
}

/// Imports the bundled build (the version it made before when it was imported already) and plays
/// it. None when there is no bundled build or no base to import it on yet.
pub fn import() -> Option<Result<String, String>> {
    let path = path()?;
    if !build_import::has_base(&backend::installed()) {
        return None;
    }
    Some(build_import::import(&path, None, true))
}
