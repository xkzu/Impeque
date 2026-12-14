//! Implementaciones reales sobre la API de Windows.
//!
//! Es el único módulo con `unsafe`; cada bloque lleva su comentario `SAFETY:` explicando por
//! qué la llamada es correcta.

mod elevation;
mod known_folders;
mod opengl;
mod recycle_bin;
mod win_fs;

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

pub use elevation::{is_elevated, relaunch_as_admin};
pub use known_folders::{app_data_dirs, local_app_data_dir};
pub use opengl::probe_opengl;
pub use recycle_bin::WindowsRecycleBin;
pub use win_fs::WindowsFileSystem;

use crate::registry::KnownPaths;

/// Resuelve las carpetas conocidas a partir del entorno.
///
/// Si una variable falta se usa la ruta estándar; la validación de raíz en cada categoría
/// rechaza cualquier valor raro, así que un entorno manipulado no lleva a borrar otra carpeta.
#[must_use]
pub fn known_paths() -> KnownPaths {
    known_paths_from(env::temp_dir(), |name| env::var_os(name))
}

/// Igual que [`known_paths`], con el entorno inyectado (para poder probarlo).
fn known_paths_from(user_temp: PathBuf, lookup: impl Fn(&str) -> Option<OsString>) -> KnownPaths {
    let path_of = |name: &str| lookup(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let system_root = path_of("SystemRoot").unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let local_app_data = path_of("LOCALAPPDATA").unwrap_or_default();
    KnownPaths {
        user_temp,
        windows_temp: system_root.join("Temp"),
        explorer_cache: local_app_data.join(r"Microsoft\Windows\Explorer"),
        prefetch: system_root.join("Prefetch"),
    }
}

/// Idioma de la interfaz de Windows del usuario, como `LANGID` (p. ej. `0x340A` = es-CL).
#[must_use]
pub fn ui_language_id() -> u16 {
    // SAFETY: no recibe parámetros ni toca memoria de quien llama; solo devuelve un número.
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() }
}

/// Tamaño de una estructura Win32 como `u32`, que es lo que piden las APIs.
fn win_size_of<T>() -> u32 {
    // Las estructuras que se pasan a Windows miden pocos bytes; nunca superan `u32::MAX`.
    u32::try_from(size_of::<T>()).unwrap_or(u32::MAX)
}

/// Extrae el código Win32 de un error de la crate `windows`.
fn win32_code(error: &windows::core::Error) -> u32 {
    // Un HRESULT de origen Win32 es 0x8007xxxx: los 16 bits bajos son el código original.
    #[allow(clippy::cast_sign_loss)]
    let raw = error.code().0 as u32;
    raw & 0xFFFF
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path_guard::validate_root;

    #[test]
    fn known_paths_on_this_machine_are_valid_roots() {
        let paths = known_paths();
        validate_root(&paths.windows_temp, "temp").unwrap();
        validate_root(&paths.prefetch, "prefetch").unwrap();
        validate_root(&paths.explorer_cache, "explorer").unwrap();
        let temp = std::fs::canonicalize(&paths.user_temp).unwrap();
        validate_root(&temp, "temp").unwrap();
    }

    #[test]
    fn missing_or_empty_variables_fall_back_to_standard_paths() {
        let paths = known_paths_from(PathBuf::from(r"C:\T\Temp"), |name| {
            (name == "LOCALAPPDATA").then(OsString::new)
        });
        assert_eq!(paths.windows_temp, PathBuf::from(r"C:\Windows\Temp"));
        assert_eq!(paths.prefetch, PathBuf::from(r"C:\Windows\Prefetch"));
        assert_eq!(
            paths.explorer_cache,
            PathBuf::from(r"Microsoft\Windows\Explorer")
        );
        // Una ruta relativa como esta nunca pasa la validación de raíz: no se limpia nada.
        assert!(validate_root(&paths.explorer_cache, "explorer").is_err());
    }

    #[test]
    fn windows_reports_a_ui_language() {
        assert_ne!(ui_language_id(), 0);
    }

    #[test]
    fn win32_code_extracts_low_word() {
        let err = windows::core::Error::from_hresult(windows::core::HRESULT(
            0x8007_0020_u32.cast_signed(),
        ));
        assert_eq!(win32_code(&err), 32);
    }
}
