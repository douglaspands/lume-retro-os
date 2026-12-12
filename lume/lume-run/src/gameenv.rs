//! The environment of a game (game-experience-tuning D5), built in the parent before the
//! spawn: lume-run's own environment without `LANG`, `LANGUAGE`, `LC_*` and `TZ`, then
//! - `LANG` and `LANGUAGE` of the launcher's language (`settings.toml`, read for every game);
//! - `TZ=:<zoneinfo>/<zone of /etc/timezone>`, as lume-logd does, only when the zone file
//!   exists;
//! - the runner's variables (`env=` lines of the launch file), last: they win over the above;
//! - the GPU shader capture (lume-gpu 4.2, D4), only while the bench runner's switch file
//!   `$LUME_RUN/gpu-capture` exists (see `capture`). The capture variables are never taken
//!   from the inherited environment nor from a runner, so a normal launch never captures.
//!
//! `LC_ALL` is never added: musl without musl-locales keeps English messages and the `.`
//! decimal point, so logs and scripts that read command output do not change.
//!
//! Paths (defaults in parentheses): the settings file is `ROMS/system/lume/settings.toml`
//! under LUME_STORAGE (/storage); TIMEZONE_FILE (/etc/timezone) and ZONEINFO_DIR
//! (/usr/share/zoneinfo), the same variables as lume-logd.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// One variable as raw bytes (the inherited environment need not be UTF-8).
pub type Var = (Vec<u8>, Vec<u8>);

/// `LANG` and `LANGUAGE` of a launcher language; unknown or missing is English.
pub fn locale(lang: &str) -> (&'static str, &'static str) {
    match lang {
        "pt" => ("pt_BR.UTF-8", "pt_BR:pt"),
        "es" => ("es_ES.UTF-8", "es_ES:es"),
        _ => ("en_US.UTF-8", "en_US:en"),
    }
}

/// `TZ` for the zone named in `tz_file` (first line), when it is a zone name and its file
/// exists under `zoneinfo`; the same rules as lume-logd's tz_follow.
pub fn zone_tz(tz_file: &Path, zoneinfo: &Path) -> Option<String> {
    let text = std::fs::read_to_string(tz_file).ok()?;
    let zone = text.lines().next()?.trim();
    if zone.is_empty() || zone.contains("..") || !zone.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c)) {
        return None;
    }
    let file = zoneinfo.join(zone);
    file.is_file().then(|| format!(":{}", file.display()))
}

/// Variables only the GPU capture switch sets: Mesa's GLES capture (`MESA_SHADER_CAPTURE_PATH`,
/// one `.shader_test` per linked program) and the Fossilize layer (`FOSSILIZE=1` loads the
/// implicit layer, `FOSSILIZE_DUMP_PATH` is the prefix of its `.foz` databases,
/// `VK_ADD_IMPLICIT_LAYER_PATH` points the Vulkan loader at the layer unpacked on the card).
const CAPTURE_VARS: [&[u8]; 4] =
    [b"MESA_SHADER_CAPTURE_PATH", b"FOSSILIZE", b"FOSSILIZE_DUMP_PATH", b"VK_ADD_IMPLICIT_LAYER_PATH"];

/// Where `lume gpu corpus layer-install` unpacks the Fossilize test package on the card
/// (lume-gpu 4.11; keep in step with LAYER_DIR/LAYER_MANIFEST_DIR of lume_tool.gpu_corpus).
pub const CARD_LAYER_DIR: &str = "/storage/.lume-gpu/fossilize/root/usr/share/vulkan/implicit_layer.d";

fn capture_var(name: &[u8]) -> bool {
    CAPTURE_VARS.contains(&name)
}

/// Inherited variables the game environment drops (replaced by the system's own values).
fn dropped(name: &[u8]) -> bool {
    name == b"LANG" || name == b"LANGUAGE" || name == b"TZ" || name.starts_with(b"LC_") || capture_var(name)
}

/// The capture variables while the bench runner's switch file exists (lume-gpu 4.2).
///
/// The switch holds one line: the absolute capture folder the runner made for the segment,
/// writable by the game user. `<folder>/gles` turns on Mesa's GLES capture; `<folder>/vulkan`
/// turns on the Fossilize layer, and only when its implicit layer manifest is in one of
/// `layer_dirs` (the loader's own folders) or in `card_layers` (the test package unpacked on
/// the card, then also added to the loader with `VK_ADD_IMPLICIT_LAYER_PATH`); no layer: no
/// Vulkan variable at all. A missing switch, a relative path, a `..`, an odd character or a
/// missing folder gives nothing.
pub fn capture(switch: &Path, layer_dirs: &[PathBuf], card_layers: &Path) -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(switch) else { return Vec::new() };
    let dir = text.lines().next().unwrap_or("").trim();
    let safe = dir.starts_with('/')
        && dir.chars().all(|c| c.is_ascii_alphanumeric() || "/_.-".contains(c))
        && !dir.split('/').any(|p| p == "..");
    if !safe || !Path::new(dir).is_dir() {
        return Vec::new();
    }
    let dir = Path::new(dir);
    let mut vars = Vec::new();
    let gles = dir.join("gles");
    if gles.is_dir() {
        vars.push(("MESA_SHADER_CAPTURE_PATH".to_string(), gles.display().to_string()));
    }
    let vulkan = dir.join("vulkan");
    if vulkan.is_dir() {
        let on_card = !fossilize_layer(layer_dirs) && fossilize_layer(&[card_layers.to_path_buf()]);
        if on_card {
            vars.push(("VK_ADD_IMPLICIT_LAYER_PATH".to_string(), card_layers.display().to_string()));
        }
        if on_card || fossilize_layer(layer_dirs) {
            vars.push(("FOSSILIZE".to_string(), "1".to_string()));
            vars.push(("FOSSILIZE_DUMP_PATH".to_string(), vulkan.join("capture").display().to_string()));
        }
    }
    vars
}

/// True when a Fossilize implicit layer manifest (`*fossilize*.json`) is in one of `dirs`.
fn fossilize_layer(dirs: &[PathBuf]) -> bool {
    dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        n.contains("fossilize") && n.ends_with(".json")
    })
}

fn set(env: &mut Vec<Var>, name: &[u8], value: &[u8]) {
    match env.iter_mut().find(|(n, _)| n == name) {
        Some(v) => v.1 = value.to_vec(),
        None => env.push((name.to_vec(), value.to_vec())),
    }
}

/// The game environment from its parts (pure: the tests feed it directly).
pub fn build(inherited: impl IntoIterator<Item = (OsString, OsString)>, lang: &str, tz: Option<&str>, runner: &[(String, String)]) -> Vec<Var> {
    let mut env: Vec<Var> = Vec::new();
    for (k, v) in inherited {
        let (k, v) = (k.into_vec(), v.into_vec());
        if !dropped(&k) {
            set(&mut env, &k, &v);
        }
    }
    let (l, language) = locale(lang);
    set(&mut env, b"LANG", l.as_bytes());
    set(&mut env, b"LANGUAGE", language.as_bytes());
    if let Some(tz) = tz {
        set(&mut env, b"TZ", tz.as_bytes());
    }
    for (k, v) in runner {
        if !capture_var(k.as_bytes()) {
            set(&mut env, k.as_bytes(), v.as_bytes());
        }
    }
    env
}

/// `build` plus the capture variables of the switch (pure apart from reading the switch).
pub fn with_capture(mut env: Vec<Var>, capture: &[(String, String)]) -> Vec<Var> {
    for (k, v) in capture {
        if capture_var(k.as_bytes()) {
            set(&mut env, k.as_bytes(), v.as_bytes());
        }
    }
    env
}

fn env_path(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(default))
}

/// The environment of the next game: the language and the zone read now (a change made in
/// the interface counts from the next game on).
pub fn for_game(runner: &[(String, String)]) -> Vec<Var> {
    let lang = lume_core::gametext::language(&lume_core::paths::card());
    let tz = zone_tz(&env_path("TIMEZONE_FILE", "/etc/timezone"), &env_path("ZONEINFO_DIR", "/usr/share/zoneinfo"));
    let env = build(std::env::vars_os(), &lang, tz.as_deref(), runner);
    // the Vulkan implicit layer folders the loader reads (LUME_VK_LAYER_DIRS for the tests)
    let layers = std::env::var("LUME_VK_LAYER_DIRS")
        .unwrap_or_else(|_| "/usr/share/vulkan/implicit_layer.d:/etc/vulkan/implicit_layer.d".to_string());
    let layers: Vec<PathBuf> = layers.split(':').filter(|s| !s.is_empty()).map(PathBuf::from).collect();
    let card = env_path("LUME_VK_CARD_LAYER_DIR", CARD_LAYER_DIR);
    with_capture(env, &capture(&env_path("LUME_RUN", "/run/lume").join("gpu-capture"), &layers, &card))
}

/// Creates the folder of Mesa's persistent shader cache (lume-gpu 4.12) named by
/// `MESA_SHADER_CACHE_DIR` in `env` (set by lume-session). Mesa makes only the last component
/// of its path, so the parents are made here, at the first game and not at boot; later starts
/// find it and write nothing. Needs an absolute path; a failure is not an error (the games run
/// without the cache). Returns true when the folder is there afterwards.
pub fn ensure_shader_cache_dir(env: &[Var]) -> bool {
    let Some(dir) = get(env, "MESA_SHADER_CACHE_DIR") else { return false };
    let dir = PathBuf::from(OsString::from_vec(dir.to_vec()));
    dir.is_absolute() && (dir.is_dir() || std::fs::create_dir_all(&dir).is_ok())
}

/// The value of `name` in a built environment.
pub fn get<'a>(env: &'a [Var], name: &str) -> Option<&'a [u8]> {
    env.iter().find(|(n, _)| n == name.as_bytes()).map(|(_, v)| v.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs.iter().map(|(k, v)| (OsString::from(k), OsString::from(v))).collect()
    }

    fn text(env: &[Var], name: &str) -> Option<String> {
        get(env, name).map(|v| String::from_utf8_lossy(v).into_owned())
    }

    #[test]
    fn languages_map_to_locales() {
        assert_eq!(locale("en"), ("en_US.UTF-8", "en_US:en"));
        assert_eq!(locale("pt"), ("pt_BR.UTF-8", "pt_BR:pt"));
        assert_eq!(locale("es"), ("es_ES.UTF-8", "es_ES:es"));
        assert_eq!(locale(""), locale("en"));
        assert_eq!(locale("xx"), locale("en"));
    }

    #[test]
    fn inherited_locale_and_zone_are_replaced_and_the_runner_wins() {
        let inh = os(&[("PATH", "/bin"), ("LANG", "C"), ("LANGUAGE", "fr"), ("LC_ALL", "C"), ("LC_CTYPE", "C.UTF-8"),
                       ("TZ", "UTC0"), ("LCX", "kept"), ("SDL_X", "old")]);
        let runner = [("SDL_X".to_string(), "new".to_string()), ("LANG".to_string(), "C.UTF-8".to_string())];
        let env = build(inh.clone(), "pt", Some(":/z/America/Sao_Paulo"), &runner);
        assert_eq!(text(&env, "PATH").as_deref(), Some("/bin"));
        assert_eq!(text(&env, "LCX").as_deref(), Some("kept"));
        assert_eq!(text(&env, "LANGUAGE").as_deref(), Some("pt_BR:pt"));
        assert_eq!(text(&env, "TZ").as_deref(), Some(":/z/America/Sao_Paulo"));
        assert_eq!(text(&env, "LC_ALL"), None);
        assert_eq!(text(&env, "LC_CTYPE"), None);
        // the runner's variables come last and win, with no duplicates
        assert_eq!(text(&env, "SDL_X").as_deref(), Some("new"));
        assert_eq!(text(&env, "LANG").as_deref(), Some("C.UTF-8"));
        assert_eq!(env.iter().filter(|(n, _)| n == b"LANG").count(), 1);
        // no zone: the inherited TZ is gone all the same
        let env = build(inh, "es", None, &[]);
        assert_eq!(text(&env, "TZ"), None);
        assert_eq!(text(&env, "LANG").as_deref(), Some("es_ES.UTF-8"));
    }

    #[test]
    fn a_normal_launch_never_captures_shaders() {
        // inherited or runner capture variables are dropped; no switch adds nothing
        let inh = os(&[("PATH", "/bin"), ("MESA_SHADER_CAPTURE_PATH", "/tmp/x"), ("FOSSILIZE", "1"),
                       ("FOSSILIZE_DUMP_PATH", "/tmp/y"), ("VK_ADD_IMPLICIT_LAYER_PATH", "/tmp/l")]);
        let runner = [("MESA_SHADER_CAPTURE_PATH".to_string(), "/tmp/z".to_string()), ("SDL_X".to_string(), "1".to_string()),
                      ("VK_ADD_IMPLICIT_LAYER_PATH".to_string(), "/tmp/l".to_string())];
        let env = build(inh, "en", None, &runner);
        for v in ["MESA_SHADER_CAPTURE_PATH", "FOSSILIZE", "FOSSILIZE_DUMP_PATH", "VK_ADD_IMPLICIT_LAYER_PATH"] {
            assert_eq!(text(&env, v), None, "{v}");
        }
        assert_eq!(text(&env, "SDL_X").as_deref(), Some("1"));
        let dir = std::env::temp_dir().join(format!("lume-run-capture-none-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(capture(&dir.join("gpu-capture"), &[], &dir).is_empty());
        // only capture variables are ever added by with_capture
        let env = with_capture(env, &[("LD_PRELOAD".to_string(), "/x.so".to_string())]);
        assert_eq!(text(&env, "LD_PRELOAD"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_bench_switch_turns_the_capture_on() {
        let dir = std::env::temp_dir().join(format!("lume-run-capture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cap = dir.join("cap");
        std::fs::create_dir_all(cap.join("gles")).unwrap();
        std::fs::create_dir_all(cap.join("vulkan")).unwrap();
        std::fs::create_dir_all(dir.join("layers")).unwrap();
        let switch = dir.join("gpu-capture");
        std::fs::write(&switch, format!("{}\n", cap.display())).unwrap();
        let layers = [dir.join("layers"), dir.join("missing")];
        let card = dir.join("card/implicit_layer.d");
        std::fs::create_dir_all(&card).unwrap();
        // GLES only while the Fossilize layer is not installed
        let vars = capture(&switch, &layers, &card);
        assert_eq!(vars, vec![("MESA_SHADER_CAPTURE_PATH".to_string(), cap.join("gles").display().to_string())]);
        // the test package unpacked on the card (lume gpu corpus layer-install): the loader is
        // pointed at it
        std::fs::write(card.join("VkLayer_fossilize.json"), "{}").unwrap();
        let vars = capture(&switch, &layers, &card);
        assert_eq!(vars.len(), 4);
        let env = with_capture(build(os(&[("PATH", "/bin")]), "en", None, &[]), &vars);
        assert_eq!(text(&env, "VK_ADD_IMPLICIT_LAYER_PATH"), Some(card.display().to_string()));
        assert_eq!(text(&env, "FOSSILIZE").as_deref(), Some("1"));
        // installed in a folder of the loader: no extra folder
        std::fs::write(dir.join("layers/VkLayer_fossilize.json"), "{}").unwrap();
        let vars = capture(&switch, &layers, &card);
        assert_eq!(vars.len(), 3);
        let env = with_capture(build(os(&[("PATH", "/bin")]), "en", None, &[]), &vars);
        assert_eq!(text(&env, "VK_ADD_IMPLICIT_LAYER_PATH"), None);
        assert_eq!(text(&env, "FOSSILIZE").as_deref(), Some("1"));
        assert_eq!(text(&env, "FOSSILIZE_DUMP_PATH"), Some(cap.join("vulkan/capture").display().to_string()));
        assert_eq!(text(&env, "MESA_SHADER_CAPTURE_PATH"), Some(cap.join("gles").display().to_string()));
        // a bad switch gives nothing
        for bad in ["relative/dir\n".to_string(), format!("{}/../cap\n", cap.display()), format!("{} x\n", cap.display()),
                    format!("{}/none\n", cap.display()), "\n".to_string()] {
            std::fs::write(&switch, &bad).unwrap();
            assert!(capture(&switch, &layers, &card).is_empty(), "{bad:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_shader_cache_variables_pass_through_and_the_folder_is_made() {
        let dir = std::env::temp_dir().join(format!("lume-run-shadercache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = dir.join(".cache/mesa");
        let inh = os(&[("PATH", "/bin"), ("MESA_SHADER_CACHE_DIR", cache.to_str().unwrap()), ("MESA_SHADER_CACHE_MAX_SIZE", "64M")]);
        let env = build(inh, "en", None, &[]);
        assert_eq!(text(&env, "MESA_SHADER_CACHE_MAX_SIZE").as_deref(), Some("64M"));
        assert!(!cache.exists());
        assert!(ensure_shader_cache_dir(&env));
        assert!(cache.is_dir());
        assert!(ensure_shader_cache_dir(&env), "an existing folder is fine");
        // no variable, or a relative path: nothing is made
        assert!(!ensure_shader_cache_dir(&build(os(&[("PATH", "/bin")]), "en", None, &[])));
        assert!(!ensure_shader_cache_dir(&build(os(&[("MESA_SHADER_CACHE_DIR", "rel/mesa")]), "en", None, &[])));
        assert!(!Path::new("rel/mesa").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zone_follows_lume_logd_rules() {
        let dir = std::env::temp_dir().join(format!("lume-run-gameenv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("zoneinfo/Test")).unwrap();
        std::fs::write(dir.join("zoneinfo/Test/Plus3"), "").unwrap();
        let (tzf, zi) = (dir.join("timezone"), dir.join("zoneinfo"));
        assert_eq!(zone_tz(&tzf, &zi), None);
        std::fs::write(&tzf, "Test/Plus3\n").unwrap();
        assert_eq!(zone_tz(&tzf, &zi), Some(format!(":{}/Test/Plus3", zi.display())));
        for bad in ["../../etc/passwd\n", "Test/None\n", "Test/Plus3;x\n", "\n", "Test\n"] {
            std::fs::write(&tzf, bad).unwrap();
            assert_eq!(zone_tz(&tzf, &zi), None, "{bad:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
