//! Datos propios del programa en el perfil del usuario, y cómo se borran al desinstalar.
//!
//! El programa guarda solo dos cosas fuera de su carpeta de instalación:
//! - `%APPDATA%\impeque`: preferencias (tema, idioma, antigüedad mínima).
//! - `%LOCALAPPDATA%\impeque`: el log.
//!
//! El desinstalador ejecuta el programa con [`UNINSTALL_FLAG`] para borrarlas. Las rutas las resuelve
//! `platform::app_data_dirs` con la API de Windows, no con variables de entorno. Como corre con
//! los permisos de quien desinstala, solo puede tocar su propio perfil.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::path_guard::validate_root;

/// Nombre de las carpetas del programa en `%APPDATA%` y `%LOCALAPPDATA%`.
pub const APP_ID: &str = "impeque";

/// Argumento con el que el desinstalador pide borrar los datos del usuario.
pub const UNINSTALL_FLAG: &str = "--uninstall-cleanup";

/// `FILE_ATTRIBUTE_REPARSE_POINT`: junction, enlace simbólico u otro punto de reanálisis.
const REPARSE_POINT: u32 = 0x400;

/// Resultado de [`purge`].
#[derive(Debug, Default)]
pub struct PurgeReport {
    /// Carpetas borradas.
    pub removed: Vec<PathBuf>,
    /// Carpetas que no se pudieron borrar, con el motivo.
    pub failed: Vec<(PathBuf, io::Error)>,
}

/// Borra las carpetas indicadas con todo su contenido.
///
/// Una carpeta que no existe se ignora. Cada una se valida antes de tocarla: tiene que llamarse
/// exactamente [`APP_ID`], ser una ruta absoluta razonable y no ser un reparse point, de modo
/// que una variable de entorno manipulada no pueda llevar a borrar otra cosa.
/// `fs::remove_dir_all` no sigue junctions ni enlaces que haya adentro: los borra como enlace.
#[must_use]
pub fn purge(dirs: &[PathBuf]) -> PurgeReport {
    let mut report = PurgeReport::default();
    for dir in dirs {
        match purge_one(dir) {
            Ok(true) => report.removed.push(dir.clone()),
            Ok(false) => {}
            Err(e) => report.failed.push((dir.clone(), e)),
        }
    }
    report
}

/// Devuelve `Ok(false)` si la carpeta no existía.
fn purge_one(dir: &Path) -> io::Result<bool> {
    check_is_app_dir(dir)?;
    let metadata = match fs::symlink_metadata(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    if metadata.file_attributes() & REPARSE_POINT != 0 || !metadata.is_dir() {
        return Err(refused(dir));
    }
    fs::remove_dir_all(dir)?;
    Ok(true)
}

fn check_is_app_dir(dir: &Path) -> io::Result<()> {
    let exact_leaf = dir
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(APP_ID));
    if dir.is_absolute() && exact_leaf && validate_root(dir, APP_ID).is_ok() {
        Ok(())
    } else {
        Err(refused(dir))
    }
}

fn refused(dir: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("no es una carpeta de datos del programa: {}", dir.display()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().to_path_buf();
        (tmp, base)
    }

    fn fill(dir: &Path) {
        fs::create_dir_all(dir.join("data")).unwrap();
        fs::write(dir.join("data").join("app.ron"), "(theme: Light)").unwrap();
        fs::write(dir.join("impeque.log"), "log").unwrap();
    }

    #[test]
    fn removes_everything_inside_the_app_dirs() {
        let (_tmp, base) = sandbox();
        let roaming = base.join("Roaming").join(APP_ID);
        let local = base.join("Local").join(APP_ID);
        fill(&roaming);
        fill(&local);
        let sibling = base.join("Roaming").join("otro-programa");
        fs::create_dir_all(&sibling).unwrap();

        let report = purge(&[roaming.clone(), local.clone()]);

        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(report.removed, [roaming.clone(), local.clone()]);
        assert!(!roaming.exists() && !local.exists());
        assert!(sibling.exists(), "solo se borra la carpeta del programa");
    }

    #[test]
    fn missing_dirs_are_not_an_error() {
        let (_tmp, base) = sandbox();
        let report = purge(&[base.join("Roaming").join(APP_ID)]);
        assert!(report.removed.is_empty() && report.failed.is_empty());
    }

    #[test]
    fn dirs_with_another_name_are_refused() {
        let (_tmp, base) = sandbox();
        let other = base.join("Roaming").join("Documentos");
        fill(&other);
        let numbered = base.join("Roaming").join(APP_ID).join("2");
        fill(&numbered);

        let report = purge(&[other.clone(), numbered.clone(), PathBuf::from(APP_ID)]);

        assert_eq!(report.failed.len(), 3);
        assert_eq!(report.removed, Vec::<PathBuf>::new());
        assert!(other.join("data").join("app.ron").exists());
        assert!(numbered.join("data").join("app.ron").exists());
    }

    #[test]
    fn shallow_paths_are_refused() {
        let report = purge(&[PathBuf::from(r"C:\impeque")]);
        assert_eq!(report.failed.len(), 1);
    }

    #[test]
    fn a_file_with_the_app_name_is_refused() {
        let (_tmp, base) = sandbox();
        let file = base.join("Roaming").join(APP_ID);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "no soy carpeta").unwrap();

        let report = purge(std::slice::from_ref(&file));

        assert_eq!(report.failed.len(), 1);
        assert!(file.exists());
    }

    #[test]
    fn unreadable_metadata_is_reported() {
        // Un nombre con caracteres inválidos hace fallar la consulta con un error distinto de
        // NotFound; la carpeta se informa como fallida, no se da por inexistente.
        let (_tmp, base) = sandbox();
        let bad = base.join("Roaming\u{0}x").join(APP_ID);
        let report = purge(&[bad]);
        assert_eq!(report.failed.len(), 1);
    }

    #[test]
    fn a_junction_with_the_app_name_is_not_followed() {
        let (_tmp, base) = sandbox();
        let target = base.join("importante");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("tesis.docx"), "no borrar").unwrap();
        let link = base.join("Roaming").join(APP_ID);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .unwrap();
        assert!(status.status.success());

        let report = purge(std::slice::from_ref(&link));

        assert_eq!(report.failed.len(), 1);
        assert!(target.join("tesis.docx").exists());
    }

    #[test]
    fn junctions_inside_are_removed_as_links_not_followed() {
        let (_tmp, base) = sandbox();
        let target = base.join("importante");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("tesis.docx"), "no borrar").unwrap();
        let app = base.join("Roaming").join(APP_ID);
        fill(&app);
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(app.join("trampa"))
            .arg(&target)
            .output()
            .unwrap();
        assert!(status.status.success());

        let report = purge(std::slice::from_ref(&app));

        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert!(!app.exists());
        assert!(target.join("tesis.docx").exists());
    }
}
