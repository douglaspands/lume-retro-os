//! Fixed paths of the image and of the ROMS card (lume-launcher D4-D6, docs/CATALOG.md).
//! Every path can be moved with an environment variable so tests and the VM can point the
//! programs at a fixture tree.

use std::path::PathBuf;

fn env_or(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(default))
}

/// ROMS partition (`/storage`).
pub fn storage() -> PathBuf {
    env_or("LUME_STORAGE", "/storage")
}

/// Image data (`/usr/share/lume`): runners.d, themes, fonts, texts.
pub fn share() -> PathBuf {
    env_or("LUME_SHARE", "/usr/share/lume")
}

/// System catalog.
pub fn catalog() -> PathBuf {
    env_or("LUME_CATALOG", "/usr/share/lume/systems.json")
}

/// Folder of the libretro cores.
pub fn cores_dir() -> PathBuf {
    env_or("LUME_CORES", "/usr/lib/libretro")
}

/// Runtime folder of the launcher (`$XDG_RUNTIME_DIR/lume`): launch and state files.
pub fn runtime() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(d) => PathBuf::from(d).join("lume"),
        None => PathBuf::from("/tmp/lume"),
    }
}

/// Runtime folder of the system services (`$LUME_RUN`, default `/run/lume`, tmpfs): the
/// request folders, FIFOs and state files of the services.
pub fn run() -> PathBuf {
    env_or("LUME_RUN", "/run/lume")
}

/// The folder (or file) of one service in [`run`]: `/run/lume/<name>`.
pub fn service_dir(name: &str) -> PathBuf {
    run().join(name)
}

/// The .info files of the installed cores (`$LUME_INFO`, default
/// `/usr/share/lume/libretro-info`).
pub fn info_dir() -> PathBuf {
    env_or("LUME_INFO", "/usr/share/lume/libretro-info")
}

/// The socket of the input daemon (`$LUME_INPUT_SOCK`, default `/run/lume/input.sock`).
pub fn input_sock() -> PathBuf {
    env_or("LUME_INPUT_SOCK", "/run/lume/input.sock")
}

/// RetroArch's user config, the one the frontend script gives it (`$HOME/.config/retroarch/
/// retroarch.cfg`, /home/game without HOME); LUME_RA_CFG moves it for the tests.
pub fn retroarch_cfg() -> PathBuf {
    if let Some(p) = std::env::var_os("LUME_RA_CFG") {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/home/game"));
    home.join(".config/retroarch/retroarch.cfg")
}

/// RetroArch's factory user config, with the build's language (`lume build --lang`).
pub fn retroarch_factory_cfg() -> PathBuf {
    share().join("factory/retroarch/retroarch.cfg")
}

/// Launcher folder on the card (`ROMS/system/lume`).
pub fn card() -> PathBuf {
    storage().join("system/lume")
}

pub fn roms() -> PathBuf {
    storage().join("roms")
}

/// Machine architecture as the catalog names it (`x86_64`, `aarch64`, `armv7`).
pub fn arch() -> String {
    if let Some(a) = std::env::var_os("LUME_ARCH") {
        return a.to_string_lossy().into_owned();
    }
    match std::env::consts::ARCH {
        "arm" => "armv7".into(),
        other => other.into(),
    }
}
