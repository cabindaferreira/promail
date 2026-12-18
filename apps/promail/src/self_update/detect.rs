//! How a copy on Linux or FreeBSD was installed, among the ways Promail ships there: the
//! Flatpak bundle, the AppImage, the `.deb` and `.rpm` packages, and the `.tar.gz` unpacked
//! somewhere. The ways each one is told apart follow craft-libs' updater (`craft-update`), which
//! the other Craft apps use: Flatpak's sandbox, `APPIMAGE`, the package tools' own records, and a
//! tree laid out as the tarball's.

use std::path::{Path, PathBuf};

use super::{Kind, Package};

/// Promail's id: its package's name is `promail`; its Flatpak and desktop entry's this.
const APP_ID: &str = promail_ui_egui::APP_ID;

/// What detection asks of the system, so tests can answer for it.
pub(super) struct Probe<'a> {
    /// An environment variable, if set.
    pub env: &'a dyn Fn(&str) -> Option<PathBuf>,
    /// Whether a file is there.
    pub file: &'a dyn Fn(&Path) -> bool,
    /// A folder's own path, links and `..` resolved; `None` when it isn't there.
    pub canonical: &'a dyn Fn(&Path) -> Option<PathBuf>,
    /// Whether this user may make files in a folder.
    pub writable: &'a dyn Fn(&Path) -> bool,
    /// Whether the package tool of a kind has Promail installed.
    pub package: &'a dyn Fn(Package) -> bool,
    /// FreeBSD, where only the tarball is shipped.
    pub freebsd: bool,
}

/// How the copy at `exe` was installed, if the updater can update it.
pub(super) fn unix_kind(exe: &Path, p: &Probe) -> Option<Kind> {
    if !p.freebsd {
        // In Flatpak's sandbox (Promail is shipped as a bundle only: a copy from a repository
        // would be that repository's to update, and Promail is in none).
        if (p.env)("FLATPAK_ID").is_some_and(|id| id.as_os_str() == APP_ID) || (p.file)(Path::new("/.flatpak-info")) {
            return Some(Kind::Flatpak);
        }
        // Replaced by a rename beside it: its folder must be ours to write (an AppImage kept in
        // /opt by root keeps File › About's Download link). Only Promail's own: an AppImage
        // that opens a link or a file passes its `APPIMAGE` on to the program it starts, so a
        // Promail started by another AppImage (a browser's `mailto:` link) put its update over
        // that one's file. Promail's own runs from inside its image (`APPDIR`).
        if let Some(image) = (p.env)("APPIMAGE").filter(|i| (p.file)(i))
            && runs_from_image(exe, (p.env)("APPDIR").as_deref(), p.canonical)
        {
            if !image.parent().is_some_and(|d| (p.writable)(d)) {
                log::info!("updates: {} is in a folder this user can't write, so it isn't replaced", image.display());
                return None;
            }
            return Some(Kind::AppImage(image));
        }
        // The packages put it in /usr/bin; their tool says whether it's theirs.
        if exe == Path::new("/usr/bin/promail") {
            return [Package::Deb, Package::Rpm].into_iter().find(|k| (p.package)(*k)).map(|k| Kind::Package(k, exe.to_path_buf()));
        }
    }
    // The tarball's tree: bin/promail beside share/, with Promail's AppStream file in it.
    let bin = exe.parent()?;
    let root = bin.parent()?;
    let system = [Path::new("/usr"), Path::new("/usr/local"), Path::new("/")].contains(&root);
    if bin.file_name()? != "bin" || system || !(p.file)(&root.join("share/metainfo").join(format!("{APP_ID}.metainfo.xml"))) {
        return None;
    }
    if !(p.writable)(root) {
        log::info!("updates: {} is in a folder this user can't write, so it isn't replaced", root.display());
        return None;
    }
    Some(Kind::Tarball(root.to_path_buf()))
}

/// Whether `exe` runs from the AppImage mounted at `appdir`; anything unclear counts as not. One
/// inherited from another program then goes on to the checks below: this copy is updated as
/// what it is (a package, the tarball), or not at all, never over that program's file.
fn runs_from_image(exe: &Path, appdir: Option<&Path>, canonical: &dyn Fn(&Path) -> Option<PathBuf>) -> bool {
    let Some(appdir) = appdir.filter(|d| d.has_root()).and_then(canonical) else { return false };
    // No image is mounted at the root, where every program would count as inside it.
    appdir.parent().is_some() && exe.starts_with(&appdir)
}

/// Whether the package tool of `kind` has Promail installed (`dpkg-query`, `rpm -q`).
pub(super) fn installed_package(kind: Package) -> bool {
    let out = match kind {
        Package::Deb => std::process::Command::new("dpkg-query").args(["-W", "-f", "${db:Status-Status}", "promail"]).output(),
        Package::Rpm => std::process::Command::new("rpm").args(["-q", "promail"]).output(),
    };
    out.is_ok_and(|o| o.status.success() && (kind == Package::Rpm || String::from_utf8_lossy(&o.stdout).trim() == "installed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(exe: &str, env: &[(&str, &str)], files: &[&str], writable: bool, package: Option<Package>, freebsd: bool) -> Option<Kind> {
        let env = |k: &str| env.iter().find(|(n, _)| *n == k).map(|(_, v)| PathBuf::from(v));
        let file = |f: &Path| files.iter().any(|x| Path::new(x) == f);
        let writable = |_: &Path| writable;
        let package = |k: Package| package == Some(k);
        // The folders in these tests are their own paths.
        let canonical = |p: &Path| Some(p.to_path_buf());
        unix_kind(Path::new(exe), &Probe { env: &env, file: &file, canonical: &canonical, writable: &writable, package: &package, freebsd })
    }

    /// Each way Promail ships on Linux and FreeBSD is told apart; one this user can't update,
    /// or that isn't Promail's own, isn't taken.
    #[test]
    fn the_install_kind_on_linux_and_freebsd() {
        let meta = "/home/zoe/Apps/promail-0.33.0-linux-x86_64/share/metainfo/io.github.cabindaferreira.Promail.metainfo.xml";
        let tree = "/home/zoe/Apps/promail-0.33.0-linux-x86_64/bin/promail";
        // The Flatpak sandbox, whatever else is there.
        assert_eq!(kind("/app/bin/promail", &[("FLATPAK_ID", "io.github.cabindaferreira.Promail")], &[], false, None, false), Some(Kind::Flatpak));
        assert_eq!(kind("/app/bin/promail", &[], &["/.flatpak-info"], false, None, false), Some(Kind::Flatpak));
        // An AppImage, where it can be renamed over.
        let image = "/home/zoe/Promail.AppImage";
        let mounted = [("APPIMAGE", image), ("APPDIR", "/tmp/.mount_x")];
        assert_eq!(kind("/tmp/.mount_x/usr/bin/promail", &mounted, &[image], true, None, false), Some(Kind::AppImage(image.into())));
        assert_eq!(kind("/tmp/.mount_x/usr/bin/promail", &mounted, &[image], false, None, false), None);
        // Another program's AppImage, passed on to the Promail it started: never replaced. This
        // copy is what it is (a package here), or nothing the updater replaces.
        let browser = "/home/zoe/Browser.AppImage";
        let theirs = [("APPIMAGE", browser), ("APPDIR", "/tmp/.mount_b")];
        assert_eq!(
            kind("/usr/bin/promail", &theirs, &[browser], true, Some(Package::Deb), false),
            Some(Kind::Package(Package::Deb, "/usr/bin/promail".into()))
        );
        assert_eq!(kind("/tmp/.mount_x/usr/bin/promail", &theirs, &[browser], true, None, false), None);
        for appdir in [None, Some("/"), Some("tmp/.mount_x"), Some("/tmp/.mount_xy")] {
            let env: Vec<(&str, &str)> = [("APPIMAGE", browser)].into_iter().chain(appdir.map(|d| ("APPDIR", d))).collect();
            assert_eq!(kind("/tmp/.mount_x/usr/bin/promail", &env, &[browser], true, None, false), None, "{appdir:?}");
        }
        // The packages, by their tools' word.
        for p in [Package::Deb, Package::Rpm] {
            assert_eq!(kind("/usr/bin/promail", &[], &[], false, Some(p), false), Some(Kind::Package(p, "/usr/bin/promail".into())));
        }
        assert_eq!(kind("/usr/bin/promail", &[], &[], false, None, false), None, "put there some other way");
        // The tarball's tree, where it can be written; on FreeBSD too, and only that.
        assert_eq!(kind(tree, &[], &[meta], true, None, false), Some(Kind::Tarball("/home/zoe/Apps/promail-0.33.0-linux-x86_64".into())));
        assert_eq!(kind(tree, &[], &[meta], true, None, true), Some(Kind::Tarball("/home/zoe/Apps/promail-0.33.0-linux-x86_64".into())));
        assert_eq!(kind(tree, &[], &[meta], false, None, false), None, "a folder this user can't write");
        assert_eq!(kind(tree, &[], &[], true, None, false), None, "not the tarball's tree");
        assert_eq!(kind("/home/zoe/promail/target/release/promail", &[], &[], true, None, false), None, "a developer's build");
        assert_eq!(
            kind("/usr/local/bin/promail", &[], &["/usr/local/share/metainfo/io.github.cabindaferreira.Promail.metainfo.xml"], true, None, true),
            None
        );
        assert_eq!(
            kind("/app/bin/promail", &[("FLATPAK_ID", "io.github.cabindaferreira.Promail")], &[], false, None, true),
            None,
            "no Flatpak on FreeBSD"
        );
    }
}
