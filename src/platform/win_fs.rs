//! Sistema de archivos real con borrado seguro por handle.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_DIR_NOT_EMPTY, ERROR_FILE_NOT_FOUND, ERROR_INVALID_PARAMETER,
    ERROR_NOT_SUPPORTED, ERROR_PATH_NOT_FOUND, ERROR_SHARING_VIOLATION, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, DELETE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_ATTRIBUTE_TAG_INFO, FILE_DISPOSITION_FLAG_DELETE,
    FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
    FILE_DISPOSITION_INFO, FILE_DISPOSITION_INFO_EX, FILE_DISPOSITION_INFO_EX_FLAGS,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_NAME_NORMALIZED,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FileAttributeTagInfo, FileDispositionInfo, FileDispositionInfoEx,
    GETFINALPATHNAMEBYHANDLE_FLAGS, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
    OPEN_EXISTING, SetFileInformationByHandle, VOLUME_NAME_DOS,
};
use windows::core::HSTRING;

use super::win32_code;
use crate::error::RemoveError;
use crate::fs::{Entry, EntryKind, FileSystem};
use crate::path_guard::is_inside_root;

/// Largo máximo de una ruta extendida de Windows, en caracteres UTF-16.
const MAX_EXTENDED_PATH: usize = 32_768;

/// Sistema de archivos real de Windows.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsFileSystem;

impl FileSystem for WindowsFileSystem {
    fn list_dir(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for item in fs::read_dir(dir)? {
            // Una entrada que desaparece durante el listado simplemente se ignora.
            let Ok(item) = item else { continue };
            // En Windows, `DirEntry::metadata` no sigue enlaces.
            let Ok(meta) = item.metadata() else { continue };
            entries.push(to_entry(item.path(), &meta));
        }
        Ok(entries)
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        fs::canonicalize(path)
    }

    fn remove(&self, path: &Path, root: &Path, kind: EntryKind) -> Result<(), RemoveError> {
        if !is_inside_root(path, root) {
            return Err(RemoveError::OutsideRoot);
        }
        let handle = open_no_follow(path)?;
        check_attributes(&handle, kind)?;
        let real_path = final_path(&handle)?;
        if !is_inside_root(&real_path, root) {
            log::warn!(
                "{} resuelve a {} fuera de la raíz; no se borra",
                path.display(),
                real_path.display()
            );
            return Err(RemoveError::OutsideRoot);
        }
        mark_for_deletion(&handle)
        // Al soltar `handle` se cierra y Windows completa el borrado.
    }
}

fn to_entry(path: PathBuf, meta: &fs::Metadata) -> Entry {
    let is_reparse = meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
    let kind = if is_reparse {
        EntryKind::Link
    } else if meta.is_dir() {
        EntryKind::Dir
    } else {
        EntryKind::File
    };
    // Sin fecha legible se asume "ahora": ante la duda, el archivo se trata como reciente.
    let now = SystemTime::now();
    let modified = meta.modified().unwrap_or(now);
    let created = meta.created().unwrap_or(now);
    Entry {
        path,
        kind,
        size: if kind == EntryKind::File {
            meta.len()
        } else {
            0
        },
        last_touched: modified.max(created),
    }
}

/// Abre la entrada sin seguir el último componente si es un enlace.
fn open_no_follow(path: &Path) -> Result<OwnedHandle, RemoveError> {
    let wide = HSTRING::from(path);
    // SAFETY: `wide` es una cadena UTF-16 terminada en nulo que vive durante la llamada; no se
    // pasan atributos de seguridad ni plantilla. El handle devuelto pasa a ser propiedad de
    // `OwnedHandle`, que lo cierra una sola vez.
    let raw = unsafe {
        CreateFileW(
            &wide,
            (DELETE | FILE_READ_ATTRIBUTES).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }
    .map_err(classify)?;
    // SAFETY: `raw` es un handle válido recién abierto y nadie más lo posee.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw.0) })
}

fn as_handle(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

fn check_attributes(handle: &OwnedHandle, kind: EntryKind) -> Result<(), RemoveError> {
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: `info` es un buffer del tamaño exacto que se declara y vive durante la llamada.
    unsafe {
        GetFileInformationByHandleEx(
            as_handle(handle),
            FileAttributeTagInfo,
            (&raw mut info).cast(),
            super::win_size_of::<FILE_ATTRIBUTE_TAG_INFO>(),
        )
    }
    .map_err(classify)?;
    if info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(RemoveError::IsLink);
    }
    let is_dir = info.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    if is_dir != (kind == EntryKind::Dir) {
        return Err(RemoveError::KindMismatch);
    }
    Ok(())
}

/// Ruta real a la que apunta el handle, con todos los enlaces intermedios resueltos.
fn final_path(handle: &OwnedHandle) -> Result<PathBuf, RemoveError> {
    let mut buffer = vec![0_u16; MAX_EXTENDED_PATH];
    // SAFETY: el buffer es válido para escritura en toda su longitud, que la crate informa.
    let len = unsafe {
        GetFinalPathNameByHandleW(
            as_handle(handle),
            &mut buffer,
            GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
        )
    } as usize;
    // Si el buffer no alcanza, la API devuelve el tamaño necesario (mayor que el buffer) y
    // `get` da `None`; si falla devuelve 0 y queda un trozo vacío.
    let wide = buffer
        .get(..len)
        .filter(|w| !w.is_empty())
        .ok_or_else(io::Error::last_os_error)?;
    Ok(PathBuf::from(OsString::from_wide(wide)))
}

fn mark_for_deletion(handle: &OwnedHandle) -> Result<(), RemoveError> {
    let info = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_INFO_EX_FLAGS(
            FILE_DISPOSITION_FLAG_DELETE.0
                | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0
                | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0,
        ),
    };
    // SAFETY: `info` es la estructura que corresponde a `FileDispositionInfoEx` y vive durante
    // la llamada.
    let result = unsafe {
        SetFileInformationByHandle(
            as_handle(handle),
            FileDispositionInfoEx,
            (&raw const info).cast(),
            super::win_size_of::<FILE_DISPOSITION_INFO_EX>(),
        )
    };
    match result {
        Ok(()) => Ok(()),
        // Sistemas de archivos sin la variante extendida (FAT, algunas unidades de red).
        Err(e) if is_unsupported(&e) => mark_for_deletion_legacy(handle),
        Err(e) => Err(classify(e)),
    }
}

fn mark_for_deletion_legacy(handle: &OwnedHandle) -> Result<(), RemoveError> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: `info` es la estructura que corresponde a `FileDispositionInfo` y vive durante
    // la llamada.
    unsafe {
        SetFileInformationByHandle(
            as_handle(handle),
            FileDispositionInfo,
            (&raw const info).cast(),
            super::win_size_of::<FILE_DISPOSITION_INFO>(),
        )
    }
    .map_err(classify)
}

fn is_unsupported(error: &windows::core::Error) -> bool {
    let code = win32_code(error);
    code == ERROR_INVALID_PARAMETER.0 || code == ERROR_NOT_SUPPORTED.0
}

#[allow(clippy::needless_pass_by_value)] // firma pensada para `map_err(classify)`
fn classify(error: windows::core::Error) -> RemoveError {
    match win32_code(&error) {
        c if c == ERROR_SHARING_VIOLATION.0 => RemoveError::InUse,
        c if c == ERROR_ACCESS_DENIED.0 => RemoveError::AccessDenied,
        c if c == ERROR_FILE_NOT_FOUND.0 || c == ERROR_PATH_NOT_FOUND.0 => RemoveError::NotFound,
        c if c == ERROR_DIR_NOT_EMPTY.0 => RemoveError::NotEmpty,
        #[allow(clippy::cast_possible_wrap)]
        c => RemoveError::Io(io::Error::from_raw_os_error(c as i32)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::HRESULT;

    fn err(code: u32) -> windows::core::Error {
        #[allow(clippy::cast_possible_wrap)]
        windows::core::Error::from_hresult(HRESULT((0x8007_0000 | code) as i32))
    }

    #[test]
    fn classify_maps_known_codes() {
        assert!(matches!(classify(err(32)), RemoveError::InUse));
        assert!(matches!(classify(err(5)), RemoveError::AccessDenied));
        assert!(matches!(classify(err(2)), RemoveError::NotFound));
        assert!(matches!(classify(err(3)), RemoveError::NotFound));
        assert!(matches!(classify(err(145)), RemoveError::NotEmpty));
        assert!(matches!(classify(err(1)), RemoveError::Io(_)));
    }

    #[test]
    fn legacy_deletion_works_on_a_real_file() {
        // La variante sin `Ex` solo se usa en FAT o algunas unidades de red; aquí se ejercita
        // directamente sobre NTFS para comprobar que la llamada está bien formada.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.tmp");
        std::fs::write(&path, "x").unwrap();
        let handle = open_no_follow(&path).unwrap();
        mark_for_deletion_legacy(&handle).unwrap();
        drop(handle);
        assert!(!path.exists());
    }

    #[test]
    fn unsupported_codes_trigger_legacy_fallback() {
        assert!(is_unsupported(&err(87)));
        assert!(is_unsupported(&err(50)));
        assert!(!is_unsupported(&err(5)));
    }
}
