//! Publication d'une version par le créateur : ses binaires (version
//! « release ») sont rangés par empreinte, puis la fiche de version est
//! signée avec sa clé. Les pairs la récupèrent ensuite d'eux-mêmes.

use std::path::{Path, PathBuf};
use std::process::Command;

use veldra_core::release::{self, Package, Release, ReleaseBody, ReleaseFile};
use veldra_core::Identity;

use super::store::Store;

/// Binaires livrés, sans extension (`.exe` ajouté sous Windows).
const BINARIES: [&str; 2] = ["veldrad", "veldra"];
/// Version des binaires d'un paquet venu d'ailleurs.
const BUILD_ID: &str = "build-id.txt";

pub fn publish(store: &Store, creator: &Identity) -> Result<Release, String> {
    let build = release::current_build();
    if build == 0 {
        return Err("version compilée sans git : rien à publier".into());
    }
    let dir = binaries_dir()?;
    let mut files = Vec::new();
    for name in BINARIES {
        let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let (sha256, size) = store
            .add_file(&dir.join(&file))
            .map_err(|e| format!("{file} : {e}"))?;
        files.push(ReleaseFile {
            name: file,
            sha256,
            size,
        });
    }
    let body = ReleaseBody {
        build,
        commit: release::COMMIT.to_owned(),
        published_at: crate::import::text::now(),
        notes: super::notes::current(),
        packages: std::iter::once(Package {
            platform: release::platform(),
            files,
        })
        .chain(extra_packages(store, &extra_dir()))
        .collect(),
    };
    let signed = body.sign(creator).map_err(|e| e.to_string())?;
    store.save_release(&signed).map_err(|e| e.to_string())?;
    Ok(signed)
}

/// Paquets d'autres systèmes, compilés ailleurs (GitHub) pour la même
/// version : un dossier par plateforme dans `maj/a-publier`, avec les
/// binaires et `build-id.txt`.
fn extra_dir() -> PathBuf {
    veldra_core::paths::data_dir().join("maj").join("a-publier")
}

/// Nombre de paquets d'autres systèmes prêts pour cette version.
pub fn extra_ready() -> usize {
    ready_platforms(&extra_dir()).len()
}

fn ready_platforms(root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let platform = e.file_name().to_string_lossy().into_owned();
            let dir = e.path();
            let build = std::fs::read_to_string(dir.join(BUILD_ID)).ok()?;
            let usable = platform != release::platform()
                && platform.len() <= 40
                && platform
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                && build.trim() == release::BUILD;
            usable.then_some((platform, dir))
        })
        .collect();
    found.sort();
    found
}

fn extra_packages(store: &Store, root: &Path) -> Vec<Package> {
    let mut packages = Vec::new();
    for (platform, dir) in ready_platforms(root) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == BUILD_ID || !entry.path().is_file() {
                continue;
            }
            if let Ok((sha256, size)) = store.add_file(&entry.path()) {
                files.push(ReleaseFile { name, sha256, size });
            }
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        if !files.is_empty() && files.len() <= release::MAX_FILES {
            packages.push(Package { platform, files });
        }
    }
    packages
}

/// Dossier des binaires à publier. Une version de développement (dossier
/// `target/debug`) publie ses binaires `target/release`, à condition qu'ils
/// soient de la même version.
fn binaries_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("dossier introuvable")?.to_path_buf();
    if dir.file_name().is_some_and(|n| n == "debug") {
        let release = dir.with_file_name("release");
        if same_build(&release) {
            return Ok(release);
        }
        return Err("compilez d'abord la version release (cargo build --release)".into());
    }
    Ok(dir)
}

fn same_build(dir: &Path) -> bool {
    let exe = dir.join(format!("veldrad{}", std::env::consts::EXE_SUFFIX));
    Command::new(exe)
        .arg("build-id")
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == release::BUILD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paquets_d_autres_systemes_de_la_meme_version() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::new(root.path().join("maj"));
        let win = root.path().join("a-publier/windows-x86_64");
        std::fs::create_dir_all(&win).unwrap();
        std::fs::write(win.join("veldra.exe"), b"app").unwrap();
        std::fs::write(win.join("veldrad.exe"), b"service").unwrap();
        std::fs::write(win.join(BUILD_ID), format!("{}\n", release::BUILD)).unwrap();
        let old = root.path().join("a-publier/macos-aarch64");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("veldra"), b"app").unwrap();
        std::fs::write(old.join(BUILD_ID), "1").unwrap();

        let packages = extra_packages(&store, &root.path().join("a-publier"));
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].platform, "windows-x86_64");
        let names: Vec<_> = packages[0].files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["veldra.exe", "veldrad.exe"]);
        assert!(store.file(&packages[0].files[0].sha256).is_some());
    }
}
