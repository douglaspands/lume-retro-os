//! What the About item of the Settings shows (launcher-adjustments 17.2, D13): the system and its
//! build, the kernel, the main libraries and every installed package.
//!
//! Everything comes from files already on the console, read only when the screen asks for it, never
//! at boot (P-58), with no process started. A missing file or field is `None` ("—" on the screen).

use std::path::Path;

/// An installed package: its name and its version with the release ("3.4.20-r0").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
}

/// The versions shown by the About item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// `NAME` and `VERSION_ID` of os-release ("Lume Retro OS 0.1.0")
    pub system: Option<String>,
    /// the build id of BOOT/VERSION ("20261218-125957")
    pub build: Option<String>,
    /// the day of the build ("2026-12-18")
    pub date: Option<String>,
    pub kernel: Option<String>,
    /// the main libraries in the order of the screen: (label, version without the release)
    pub libs: Vec<(&'static str, Option<String>)>,
    /// the glibc base of the ports ("Debian 13 · glibc 2.41")
    pub ports_base: Option<String>,
    /// every installed package, by name
    pub packages: Vec<Package>,
}

/// The main libraries: the label and the package its version comes from.
const LIBS: [(&str, &str); 5] = [("SDL3", "sdl3"), ("sdl2-compat", "sdl2-compat"), ("Mesa", "mesa"), ("RetroArch", "retroarch"), ("Alpine", "alpine-release")];

/// The value of `key` in a file of `key=value` lines, without its quotes.
fn value(text: &str, key: &str) -> Option<String> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim().trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
}

/// The value of a `key: value` line of BOOT/VERSION.
fn field(text: &str, key: &str) -> Option<String> {
    text.lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The packages of an apk database: blocks of `X:value` lines split by an empty one, `P:` the name
/// and `V:` the version. Sorted by name.
pub fn parse_packages(db: &str) -> Vec<Package> {
    let mut out = Vec::new();
    let (mut name, mut version) = (None, None);
    for line in db.lines().chain(std::iter::once("")) {
        if line.is_empty() {
            if let (Some(n), Some(v)) = (name.take(), version.take()) {
                out.push(Package { name: n, version: v });
            }
        } else if let Some(n) = line.strip_prefix("P:") {
            name = Some(n.to_string());
        } else if let Some(v) = line.strip_prefix("V:") {
            version = Some(v.to_string());
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// A package version without its release: "3.4.20-r0" is "3.4.20".
fn upstream(version: &str) -> &str {
    match version.rsplit_once("-r") {
        Some((v, r)) if !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()) => v,
        _ => version,
    }
}

/// Reads everything under `root` ("/" on the console).
pub fn read(root: &Path) -> About {
    let text = |p: &str| std::fs::read_to_string(root.join(p)).ok();
    let os = text("etc/os-release").unwrap_or_default();
    let boot = text("boot/VERSION").unwrap_or_default();
    let base = text("usr/share/lume/ports-base").unwrap_or_default();
    // a package name or description outside UTF-8 must not hide the whole list
    let db = std::fs::read(root.join("lib/apk/db/installed")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let packages = parse_packages(&db);
    let version_of = |name: &str| packages.binary_search_by(|p| p.name.as_str().cmp(name)).ok().map(|i| upstream(&packages[i].version).to_string());
    About {
        system: value(&os, "NAME").map(|n| value(&os, "VERSION_ID").map_or(n.clone(), |v| format!("{n} {v}"))),
        build: field(&boot, "build"),
        date: field(&boot, "date").map(|d| d.split('T').next().unwrap_or_default().to_string()).filter(|d| !d.is_empty()),
        kernel: text("proc/sys/kernel/osrelease").map(|k| k.trim().to_string()).filter(|k| !k.is_empty()),
        libs: LIBS.iter().map(|(label, name)| (*label, version_of(name))).collect(),
        ports_base: match (value(&base, "debian"), value(&base, "glibc")) {
            (Some(d), Some(g)) => Some(format!("Debian {d} · glibc {g}")),
            _ => None,
        },
        packages,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lume-about-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (p, t) in files {
            let f = d.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, t).unwrap();
        }
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const DB: &str = "C:Q1abc=\nP:sdl3\nV:3.4.20-r0\nT:Simple DirectMedia Layer\nF:usr/lib\nR:libSDL3.so.0\n\n\
        P:mesa\nV:26.3.1-r100\n\nP:alpine-release\nV:3.25.1-r0\n\nP:retroarch\nV:1.22.2-r126\n\n\
        P:sdl2-compat\nV:2.32.74-r0\n";

    #[test]
    fn every_field_from_the_files_of_the_console() {
        let d = root("all", &[
            ("etc/os-release", "NAME=\"Lume Retro OS\"\nID=lumeretro\nVERSION_ID=0.1.0\nVERSION=\"0.1.0\"\n"),
            ("boot/VERSION", "Lume Retro OS 0.1.0\nbuild: 20261218-125957\ntarget: console\ndate: 2026-12-18T12:59:57\nlanguage: en\n"),
            ("proc/sys/kernel/osrelease", "7.3.9-lume\n"),
            ("usr/share/lume/ports-base", "debian=13\nglibc=2.41\n"),
            ("lib/apk/db/installed", DB),
        ]);
        let a = read(&d);
        assert_eq!(a.system.as_deref(), Some("Lume Retro OS 0.1.0"));
        assert_eq!((a.build.as_deref(), a.date.as_deref()), (Some("20261218-125957"), Some("2026-12-18")));
        assert_eq!(a.kernel.as_deref(), Some("7.3.9-lume"));
        assert_eq!(a.ports_base.as_deref(), Some("Debian 13 · glibc 2.41"));
        let libs: Vec<(&str, &str)> = a.libs.iter().map(|(l, v)| (*l, v.as_deref().unwrap_or("—"))).collect();
        assert_eq!(libs, [("SDL3", "3.4.20"), ("sdl2-compat", "2.32.74"), ("Mesa", "26.3.1"), ("RetroArch", "1.22.2"), ("Alpine", "3.25.1")]);
        // by name, with the release, the last block without an empty line after it included
        let pkgs: Vec<String> = a.packages.iter().map(|p| format!("{} {}", p.name, p.version)).collect();
        assert_eq!(pkgs, ["alpine-release 3.25.1-r0", "mesa 26.3.1-r100", "retroarch 1.22.2-r126", "sdl2-compat 2.32.74-r0", "sdl3 3.4.20-r0"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_missing_file_or_field_is_none_and_hides_nothing_else() {
        let d = root("missing", &[("etc/os-release", "NAME=\"Lume Retro OS\"\n"), ("usr/share/lume/ports-base", "debian=13\n"), ("lib/apk/db/installed", "P:mesa\n\nP:musl\nV:1.2.6-r3\n\n")]);
        let a = read(&d);
        assert_eq!(a.system.as_deref(), Some("Lume Retro OS"));
        assert_eq!((a.build, a.date, a.kernel, a.ports_base), (None, None, None, None));
        assert!(a.libs.iter().all(|(_, v)| v.is_none()), "the block without a version is skipped");
        assert_eq!(a.packages, [Package { name: "musl".into(), version: "1.2.6-r3".into() }]);
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(read(Path::new("/nonexistent-lume-about")).libs.len(), LIBS.len());
    }

    #[test]
    fn only_a_release_suffix_is_cut() {
        assert_eq!(upstream("3.4.20-r0"), "3.4.20");
        assert_eq!(upstream("0_git20261202-r12"), "0_git20261202");
        assert_eq!(upstream("1.0-rc1"), "1.0-rc1");
        assert_eq!(upstream("2.41"), "2.41");
    }

    #[test]
    fn a_database_of_a_whole_image_is_read_in_a_short_time() {
        // ~220 packages and ~900 KB on the console; here the same shape, twice as many packages
        let mut db = String::new();
        for i in 0..440 {
            db += &format!("C:Q1abc=\nP:pkg-{:03}\nV:1.{i}-r0\n", 439 - i);
            for f in 0..60 {
                db += &format!("R:some-file-of-the-package-{f}\nZ:Q1aaaaaaaaaaaaaaaaaaaaaaaaaaa=\n");
            }
            db.push('\n');
        }
        let t = std::time::Instant::now();
        let p = parse_packages(&db);
        assert_eq!((p.len(), p[0].name.as_str(), p[439].name.as_str()), (440, "pkg-000", "pkg-439"));
        assert!(t.elapsed().as_millis() < 1000, "{:?}", t.elapsed());
    }
}
