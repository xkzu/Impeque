//! Carpetas del perfil del usuario según Windows, no según las variables de entorno.
//!
//! El desinstalador ejecuta el programa con el usuario correcto pero con el entorno del servicio
//! Windows Installer, donde `%APPDATA%` no es la del usuario. `SHGetKnownFolderPath` pregunta al
//! sistema por el token del proceso, así que da la carpeta correcta en los dos casos.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_RoamingAppData, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath,
};
use windows::core::GUID;

use crate::app_data::APP_ID;

/// Carpetas de datos del programa (`AppData\Roaming` y `AppData\Local`) del usuario actual.
/// Una carpeta conocida que Windows no sabe resolver se omite.
#[must_use]
pub fn app_data_dirs() -> Vec<PathBuf> {
    [FOLDERID_RoamingAppData, FOLDERID_LocalAppData]
        .iter()
        .filter_map(known_folder)
        .map(|base| base.join(APP_ID))
        .collect()
}

/// Carpeta del programa en `AppData\Local` (donde va el log).
#[must_use]
pub fn local_app_data_dir() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData).map(|base| base.join(APP_ID))
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: `id` apunta a un GUID válido durante la llamada; sin token se usa el del proceso.
    let raw = unsafe { SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None) }.ok()?;
    // SAFETY: si la llamada tuvo éxito, `raw` es una cadena terminada en nulo que el sistema
    // reservó para nosotros y sigue viva hasta liberarla justo debajo.
    let path = PathBuf::from(OsString::from_wide(unsafe { raw.as_wide() }));
    // SAFETY: la cadena se reservó con CoTaskMemAlloc y se libera una sola vez.
    unsafe { CoTaskMemFree(Some(raw.0.cast_const().cast())) };
    (!path.as_os_str().is_empty()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path_guard::validate_root;

    #[test]
    fn resolves_both_profile_folders() {
        let dirs = app_data_dirs();
        assert_eq!(dirs.len(), 2);
        for dir in &dirs {
            validate_root(dir, APP_ID).unwrap();
        }
    }

    #[test]
    fn matches_the_environment_in_a_normal_session() {
        let dirs = app_data_dirs();
        let roaming = std::env::var_os("APPDATA").map(PathBuf::from).unwrap();
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap();
        assert_eq!(dirs, [roaming.join(APP_ID), local.join(APP_ID)]);
    }

    #[test]
    fn log_dir_is_the_local_one() {
        assert_eq!(local_app_data_dir().as_ref(), app_data_dirs().get(1));
    }

    #[test]
    fn unknown_folder_ids_are_skipped() {
        assert_eq!(known_folder(&GUID::from_u128(0)), None);
    }
}
