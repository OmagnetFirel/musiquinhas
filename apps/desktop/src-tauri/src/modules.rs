//! Optional modules (OMR). This is the ONLY place the app touches the network, and only
//! when the user clicks "Instalar". Every download is pinned by SHA-256.
//!
//! Audiveris is installed from its official release (jpackage image with a jlink'd Java
//! runtime) without running an installer: the MSI/DMG/DEB is unpacked into the app's data
//! folder. See docs/adr/0011-pdf-e-omr.md.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use musiquinhas_import::omr::Audiveris;

pub const AUDIVERIS_VERSION: &str = "5.11.0";
const MODULE_DIR: &str = "audiveris-5.11.0";

struct Asset {
    url: &'static str,
    sha256: &'static str,
    size: u64,
}

#[cfg(target_os = "windows")]
const AUDIVERIS: Asset = Asset {
    url: "https://github.com/Audiveris/audiveris/releases/download/5.11.0/Audiveris-5.11.0-windowsConsole-x86_64.msi",
    sha256: "5f1b4e96a12c53c7da426814b76e599363c4181e291855996e0a6878dda95f71",
    size: 85_062_430,
};
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const AUDIVERIS: Asset = Asset {
    url: "https://github.com/Audiveris/audiveris/releases/download/5.11.0/Audiveris-5.11.0-macosx-arm64.dmg",
    sha256: "17491af8b6d40153b031dd1f0815e37213f0999ef23f10586af46706e59b2eb6",
    size: 84_929_243,
};
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
const AUDIVERIS: Asset = Asset {
    url: "https://github.com/Audiveris/audiveris/releases/download/5.11.0/Audiveris-5.11.0-macosx-x86_64.dmg",
    sha256: "11794424c6f1698617836a77d2c5818c46405a3fe7388281c623c4e383fa33cb",
    size: 87_065_977,
};
#[cfg(target_os = "linux")]
const AUDIVERIS: Asset = Asset {
    url: "https://github.com/Audiveris/audiveris/releases/download/5.11.0/Audiveris-5.11.0-ubuntu22.04-x86_64.deb",
    sha256: "ae714594f40e54b1a4951fc3f914f08ae38fe5d07b7f2283b1a904fdb6e0a318",
    size: 78_048_872,
};

/// Tesseract **legacy-capable** English model from tesseract-ocr/tessdata (not
/// tessdata_fast, which Audiveris cannot use: it would silently drop tempos and lyrics).
const TESSDATA_ENG: Asset = Asset {
    url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata/c2b2e0df86272ce11be323f23f96cf656565ed41/eng.traineddata",
    sha256: "daa0c97d651c19fba3b25e81317cd697e9908c8208090c94c3905381c23fc047",
    size: 23_466_654,
};

/// Approximate download size, shown before installing.
pub fn download_size() -> u64 {
    AUDIVERIS.size + TESSDATA_ENG.size
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Manifest {
    version: String,
    /// Launcher path relative to the module folder.
    exe: String,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: &'static str,
    pub received: u64,
    pub total: u64,
}

fn modules_root(data_dir: &Path) -> PathBuf {
    data_dir.join("modules")
}

/// The installed Audiveris, if any.
pub fn audiveris(data_dir: &Path) -> Option<Audiveris> {
    let dir = modules_root(data_dir).join(MODULE_DIR);
    let manifest: Manifest =
        serde_json::from_slice(&fs::read(dir.join("module.json")).ok()?).ok()?;
    let a = Audiveris {
        exe: dir.join(manifest.exe),
        tessdata: dir.join("tessdata"),
    };
    a.check().ok().map(|()| a)
}

pub fn uninstall(data_dir: &Path) -> Result<(), String> {
    let dir = modules_root(data_dir).join(MODULE_DIR);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Downloads, verifies and unpacks Audiveris + the OCR model. Blocking; run on a thread.
pub fn install(data_dir: &Path, mut progress: impl FnMut(Progress)) -> Result<(), String> {
    let root = modules_root(data_dir);
    let final_dir = root.join(MODULE_DIR);
    let work = root.join(format!("{MODULE_DIR}.partial"));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    let package = work.join(
        AUDIVERIS
            .url
            .rsplit('/')
            .next()
            .unwrap_or("audiveris-package"),
    );
    download(&AUDIVERIS, &package, "download", &mut progress)?;

    progress(Progress {
        stage: "extract",
        received: 0,
        total: 1,
    });
    let exe = extract(&package, &work.join("app"))?;
    let _ = fs::remove_file(&package);

    let tess = work.join("tessdata");
    fs::create_dir_all(&tess).map_err(|e| e.to_string())?;
    download(
        &TESSDATA_ENG,
        &tess.join("eng.traineddata"),
        "ocr",
        &mut progress,
    )?;

    let rel = exe
        .strip_prefix(&work)
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .replace('\\', "/");
    let manifest = Manifest {
        version: AUDIVERIS_VERSION.into(),
        exe: rel,
    };
    fs::write(
        work.join("module.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let _ = fs::remove_dir_all(&final_dir);
    fs::rename(&work, &final_dir).map_err(|e| e.to_string())?;
    progress(Progress {
        stage: "done",
        received: 1,
        total: 1,
    });
    audiveris(data_dir)
        .map(|_| ())
        .ok_or_else(|| "módulo instalado, mas o Audiveris não foi encontrado".to_owned())
}

fn download(
    asset: &Asset,
    dest: &Path,
    stage: &'static str,
    progress: &mut impl FnMut(Progress),
) -> Result<(), String> {
    let mut resp = ureq::get(asset.url)
        .call()
        .map_err(|e| format!("falha no download: {e}"))?;
    let mut reader = resp
        .body_mut()
        .with_config()
        .limit(asset.size + 1024)
        .reader();
    let mut file = fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut received = 0u64;
    let mut last_report = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("falha no download: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        received += n as u64;
        if received - last_report > 512 * 1024 {
            last_report = received;
            progress(Progress {
                stage,
                received,
                total: asset.size,
            });
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    let got: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != asset.sha256 {
        let _ = fs::remove_file(dest);
        return Err(format!(
            "arquivo corrompido ou adulterado (SHA-256 {got}, esperado {})",
            asset.sha256
        ));
    }
    progress(Progress {
        stage,
        received,
        total: asset.size,
    });
    Ok(())
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{:?} falhou: {}",
            cmd.get_program(),
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(found) = find_file(&p, name) {
                return Some(found);
            }
        } else if p.file_name().is_some_and(|n| n == name) {
            return Some(p);
        }
    }
    None
}

/// Unpacks the official package without running its installer. Returns the launcher path.
#[cfg(target_os = "windows")]
fn extract(package: &Path, into: &Path) -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt;
    fs::create_dir_all(into).map_err(|e| e.to_string())?;
    // Administrative install = plain file extraction, no registry, no elevation.
    run(Command::new("msiexec")
        .arg("/a")
        .arg(package)
        .arg("/qn")
        .raw_arg(format!("TARGETDIR=\"{}\"", into.display())))?;
    // msiexec leaves a copy of the .msi in the target folder.
    if let Some(name) = package.file_name() {
        let _ = fs::remove_file(into.join(name));
    }
    find_file(into, "Audiveris.exe").ok_or_else(|| "Audiveris.exe não encontrado no pacote".into())
}

#[cfg(target_os = "macos")]
fn extract(package: &Path, into: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(into).map_err(|e| e.to_string())?;
    let mnt = into.join("mnt");
    fs::create_dir_all(&mnt).map_err(|e| e.to_string())?;
    run(Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(&mnt)
        .arg(package))?;
    let copied = run(Command::new("cp")
        .arg("-R")
        .arg(mnt.join("Audiveris.app"))
        .arg(into));
    let _ = run(Command::new("hdiutil").arg("detach").arg(&mnt));
    let _ = fs::remove_dir(&mnt);
    copied?;
    let exe = into.join("Audiveris.app/Contents/MacOS/Audiveris");
    exe.is_file()
        .then_some(exe)
        .ok_or_else(|| "Audiveris.app não encontrado no pacote".into())
}

#[cfg(target_os = "linux")]
fn extract(package: &Path, into: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(into).map_err(|e| e.to_string())?;
    if run(Command::new("dpkg-deb").arg("-x").arg(package).arg(into)).is_err() {
        // No dpkg: unpack the ar archive and its data tarball by hand.
        run(Command::new("ar").arg("x").arg(package).current_dir(into))?;
        let data = fs::read_dir(into)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("data.tar"))
            })
            .ok_or("pacote .deb sem data.tar")?;
        run(Command::new("tar").arg("-xf").arg(&data).current_dir(into))?;
    }
    find_file(into, "Audiveris").ok_or_else(|| "executável do Audiveris não encontrado".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real end-to-end install (≈110 MB download). Run on demand:
    /// `cargo test -p musiquinhas-desktop --lib modules -- --ignored --nocapture`
    #[test]
    #[ignore = "downloads the real module"]
    fn installs_into_a_temp_dir() {
        let dir = std::env::temp_dir().join(format!("mq-module-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut last = "";
        install(&dir, |p| {
            if p.stage != last {
                eprintln!("stage {} ({} / {})", p.stage, p.received, p.total);
                last = p.stage;
            }
        })
        .expect("install");
        let a = audiveris(&dir).expect("installed module is found");
        assert!(a.exe.is_file());
        assert!(a.tessdata.join("eng.traineddata").is_file());
        uninstall(&dir).unwrap();
        assert!(audiveris(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
