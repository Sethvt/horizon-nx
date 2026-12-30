//! The Ely.by game builds shipped beside the launcher, one per Minecraft version Always and
//! Forever plays: `horizon-client.exe` (Minecraft 26.4.1) and `horizon-client-26.3.exe`
//! (Minecraft 26.3, the last build before 26.4.1), without `.exe` off Windows, in the launcher's
//! own folder, put there by the setup ([`crate::installer`]) or by hand.
//!
//! The official game builds use Microsoft's session servers, so an Ely.by player shows up as
//! `Player#####` with them. When a bundled build is there, the launcher imports it on the game
//! files of an installed release or Nightly of the same Minecraft version and plays it
//! ([`import`]), at every start and after every install, so a Nightly the launcher installs never
//! takes its place.
//!
//! Game version (the switch beside Play): 26.4.1 plays in the default instance, 26.3 in its own
//! instance, "Always and Forever 26.3", made once as a copy of the default instance before 26.4.1
//! is first played there, so the 26.3 worlds stay 26.3 worlds.
use crate::backend;
use crate::build_import;
use crate::instances::{self, Instance};
use std::fs;
use std::path::PathBuf;

/// The Minecraft version Always and Forever plays by default: upstream Horizon's current one.
pub const NEW: &str = "26.4.1";
/// The version played before 26.4.1, kept to switch back to.
pub const OLD: &str = "26.3";
/// Both, in the order the switch shows them.
pub const VERSIONS: [&str; 2] = [OLD, NEW];
/// The instance 26.3 plays in.
pub const OLD_INSTANCE: &str = "Always and Forever 26.3";

/// The bundled 26.4.1 game program's file name.
pub const FILE: &str = if cfg!(windows) {
    "horizon-client.exe"
} else {
    "horizon-client"
};
/// The bundled 26.3 game program's file name.
pub const FILE_263: &str = if cfg!(windows) {
    "horizon-client-26.3.exe"
} else {
    "horizon-client-26.3"
};

/// In the data folder: the game version the switch is on.
const WANTED: &str = "af-game-version.txt";
/// In the data folder: the 26.3 instance was made (as a copy) once; it is never copied again,
/// since by then the default instance's worlds may have been opened in 26.4.1.
const COPIED: &str = "af-26.3-instance-made.txt";

/// A bundled program's file name for `version`.
pub fn file_for(version: &str) -> &'static str {
    if version == OLD { FILE_263 } else { FILE }
}

/// The bundled game program for `version`, when there is one beside the launcher.
pub fn path_for(version: &str) -> Option<PathBuf> {
    let path = backend::exe_path().parent()?.join(file_for(version));
    path.is_file().then_some(path)
}

/// The bundled 26.4.1 game program, when there is one beside the launcher.
pub fn path() -> Option<PathBuf> {
    path_for(NEW)
}

/// Whether any bundled game program is beside the launcher.
pub fn any() -> bool {
    VERSIONS.iter().any(|v| path_for(v).is_some())
}

/// The game version the switch is on: 26.4.1 unless the player chose 26.3. Remembered.
pub fn wanted() -> &'static str {
    match fs::read_to_string(backend::data_dir().join(WANTED)) {
        Ok(text) if text.trim() == OLD => OLD,
        _ => NEW,
    }
}

/// Remembers the game version the switch is on.
pub fn set_wanted(version: &str) {
    let dir = backend::data_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join(WANTED), if version == OLD { OLD } else { NEW });
    crate::browser::play(version);
}

/// Whether `instance` is the one `version` plays in.
pub fn plays_in(version: &str, instance: &Instance) -> bool {
    if version == OLD {
        instance.name == OLD_INSTANCE
    } else {
        instance.kind == instances::Kind::Default
    }
}

/// The game version an instance plays, when it is one of the two the switch picks.
pub fn version_of(instance: &Instance) -> Option<&'static str> {
    VERSIONS.into_iter().find(|v| plays_in(v, instance))
}

/// The installed release or Nightly (never an imported or developer build) whose game files are
/// Minecraft `version`'s, newest first.
pub fn base_for(version: &str, installed: &[String]) -> Option<String> {
    installed
        .iter()
        .filter(|t| backend::is_game_tag(t) || crate::nightly::date_of(t).is_some())
        .filter(|t| !build_import::is_imported(t) && !crate::developer_install::is_developer(t))
        .find(|t| backend::game_version(t) == version)
        .cloned()
}

/// A bundled 26.4.1 build that can't be imported yet: no release or Nightly for Minecraft 26.4.1
/// is installed. The launcher installs the newest one first.
pub fn waiting_for_base(installed: &[String]) -> bool {
    path().is_some() && base_for(NEW, installed).is_none()
}

/// The instance 26.3 plays in: made the first time as a copy of the default instance (its worlds,
/// options and packs), afterwards, if the player removed it, empty.
pub fn old_instance() -> Result<Instance, String> {
    if let Ok(found) = instances::find(OLD_INSTANCE) {
        return Ok(found);
    }
    let marker = backend::data_dir().join(COPIED);
    let from = if marker.is_file() {
        None
    } else {
        instances::find_id(instances::DEFAULT).ok()
    };
    let made = instances::create(OLD_INSTANCE, from.as_ref())?;
    // Made again empty (the player removed it): the default instance's settings come along
    // (options, servers, Horizon's settings files, resource and shader packs), never its worlds
    // or mods, and nothing the new folder already has is replaced.
    if from.is_none() {
        if let Ok(default) = instances::find_id(instances::DEFAULT) {
            carry_settings(&default.home, &made.home);
        }
    }
    let _ = fs::write(
        &marker,
        format!(
            "{} made {}\n",
            OLD_INSTANCE,
            if from.is_some() { "as a copy of the default instance" } else { "empty" }
        ),
    );
    Ok(made)
}

/// The instance `version` plays in.
pub fn instance_for(version: &str) -> Result<Instance, String> {
    if version == OLD {
        old_instance()
    } else {
        instances::find_id(instances::DEFAULT)
    }
}

/// Imports `version`'s bundled build on an installed base of that Minecraft version, for its
/// instance. None when there is no such bundled build, or (26.4.1) no base yet: the launcher
/// installs one.
fn import_version(version: &str, installed: &[String]) -> Option<Result<String, String>> {
    let path = path_for(version)?;
    let Some(base) = base_for(version, installed) else {
        if version == NEW {
            return None;
        }
        return Some(Err(format!(
            "Game version {version} needs a Horizon Nightly for Minecraft {version} installed \
             (2026-12-20 or older). Install one in Versions, or switch to {NEW}."
        )));
    };
    Some(instance_for(version).and_then(|instance| {
        build_import::import_for(&path, Some(base.as_str()), &instance, true)
    }))
}

/// Imports the bundled builds (the versions they made before when they were imported already)
/// for their instances: the 26.3 instance is made first, so it copies the default instance
/// before 26.4.1 is ever played there. Returns the switch's version's result, else the other's;
/// None when nothing could be imported yet.
pub fn import() -> Option<Result<String, String>> {
    let installed = backend::installed();
    let wanted = wanted();
    if path_for(NEW).is_some() || path_for(OLD).is_some() {
        if let Err(e) = old_instance() {
            eprintln!("Couldn't make the {OLD_INSTANCE} instance: {e}");
        }
    }
    let mut chosen = None;
    let mut other = None;
    for version in VERSIONS {
        let result = import_version(version, &installed);
        if version == wanted {
            chosen = result;
        } else {
            if let Some(Err(e)) = &result {
                eprintln!("Game version {version}: {e}");
            }
            other = result;
        }
    }
    chosen.or(other.filter(|r| r.is_ok()))
}

/// Settings files at a game folder's top that carry over to a new game-version folder.
fn is_setting_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    !name.ends_with(".lock")
        && !name.ends_with(".tmp")
        && (name.ends_with(".txt")
            || name.ends_with(".json")
            || name.ends_with(".toml")
            || name.starts_with("servers.dat"))
}

/// Folders that carry over whole (file by file): the packs and their settings, not worlds or mods.
const SETTING_DIRS: [&str; 3] = ["resourcepacks", "shaderpacks", "config"];

/// Copies the settings in game folder `from` into `to` (a game-version folder just made), file by
/// file, never replacing one `to` has. Best effort: a file that can't be copied is skipped.
pub fn carry_settings(from: &std::path::Path, to: &std::path::Path) {
    fn copy_missing(from: &std::path::Path, to: &std::path::Path) {
        let Ok(entries) = fs::read_dir(from) else {
            return;
        };
        let _ = fs::create_dir_all(to);
        for entry in entries.flatten() {
            let target = to.join(entry.file_name());
            match entry.file_type() {
                Ok(t) if t.is_dir() => copy_missing(&entry.path(), &target),
                Ok(t) if t.is_file() && !target.exists() => {
                    let _ = fs::copy(entry.path(), &target);
                }
                _ => {}
            }
        }
    }
    if from == to || !from.is_dir() {
        return;
    }
    let _ = fs::create_dir_all(to);
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let target = to.join(&*name);
        match entry.file_type() {
            Ok(t) if t.is_file() && is_setting_file(&name) && !target.exists() => {
                let _ = fs::copy(entry.path(), &target);
            }
            Ok(t) if t.is_dir() && SETTING_DIRS.contains(&&*name) => {
                copy_missing(&entry.path(), &target)
            }
            _ => {}
        }
    }
}
