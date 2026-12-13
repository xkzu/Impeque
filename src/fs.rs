//! Abstracción del sistema de archivos.
//!
//! El núcleo depende de este trait y no de Windows directamente (inversión de dependencias):
//! la implementación real está en [`crate::platform::WindowsFileSystem`] y los tests usan un
//! sistema de archivos en memoria.

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::error::RemoveError;

/// Tipo de una entrada tal como está en disco, sin seguir enlaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// Archivo normal.
    File,
    /// Directorio normal.
    Dir,
    /// Cualquier reparse point: symlink, junction, montaje, placeholder de `OneDrive`, etc.
    Link,
}

/// Una entrada de directorio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Ruta completa.
    pub path: PathBuf,
    /// Tipo sin seguir enlaces.
    pub kind: EntryKind,
    /// Tamaño en bytes (0 para directorios y enlaces).
    pub size: u64,
    /// La fecha más reciente entre creación y modificación.
    pub last_touched: SystemTime,
}

impl Entry {
    /// Nombre del archivo como texto, o vacío si no es UTF-16 válido.
    #[must_use]
    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

/// Operaciones de sistema de archivos que necesita el recorrido.
pub trait FileSystem: Send + Sync {
    /// Lista un directorio sin seguir enlaces.
    ///
    /// # Errors
    /// Devuelve el error de E/S si el directorio no se puede leer.
    fn list_dir(&self, dir: &Path) -> io::Result<Vec<Entry>>;

    /// Resuelve la ruta real de una carpeta raíz.
    ///
    /// # Errors
    /// Devuelve el error de E/S si la carpeta no existe.
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;

    /// Borra un archivo o un directorio vacío, solo si su ruta real está dentro de `root`.
    ///
    /// La implementación debe abrir la entrada **sin seguir el último enlace**, comprobar que no
    /// es un reparse point, comprobar la ruta final del handle contra `root` y borrar a través
    /// del mismo handle, para que nadie pueda cambiar la entrada entre la comprobación y el
    /// borrado.
    ///
    /// # Errors
    /// Ver [`RemoveError`].
    fn remove(&self, path: &Path, root: &Path, kind: EntryKind) -> Result<(), RemoveError>;
}
