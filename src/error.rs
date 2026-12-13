//! Errores tipados del núcleo. La UI los traduce con `i18n`; aquí no hay textos para el usuario.

use std::io;
use std::path::PathBuf;

/// Motivo por el que no se pudo borrar una entrada concreta.
#[derive(Debug, thiserror::Error)]
pub enum RemoveError {
    /// Otro proceso tiene el archivo abierto sin permitir borrarlo.
    #[error("la entrada está en uso por otro proceso")]
    InUse,
    /// Sin permisos (típico en carpetas de sistema sin elevación).
    #[error("acceso denegado")]
    AccessDenied,
    /// La entrada desapareció entre el recorrido y el borrado.
    #[error("la entrada ya no existe")]
    NotFound,
    /// La entrada es un reparse point (symlink, junction, placeholder de la nube...).
    #[error("la entrada es un enlace o reparse point")]
    IsLink,
    /// La ruta real de la entrada quedó fuera de la raíz permitida.
    #[error("la entrada resuelve fuera de la raíz permitida")]
    OutsideRoot,
    /// El directorio no está vacío.
    #[error("el directorio no está vacío")]
    NotEmpty,
    /// El tipo real (archivo/directorio) no coincide con el esperado.
    #[error("el tipo de la entrada cambió")]
    KindMismatch,
    /// Cualquier otro error de E/S.
    #[error("error de E/S: {0}")]
    Io(#[from] io::Error),
}

/// Error de una categoría completa (no de un archivo puntual).
#[derive(Debug, thiserror::Error)]
pub enum CategoryError {
    /// La carpeta raíz no existe o no se puede leer.
    #[error("no se pudo acceder a la carpeta {path}: {source}")]
    RootUnavailable {
        /// Carpeta que se intentó abrir.
        path: PathBuf,
        /// Error original.
        source: io::Error,
    },
    /// La raíz configurada es demasiado amplia o es una carpeta protegida del sistema.
    #[error("la carpeta {0} no es una raíz segura para limpiar")]
    UnsafeRoot(PathBuf),
    /// Falló la API de la papelera de reciclaje.
    #[error("error de la papelera de reciclaje: {0}")]
    RecycleBin(io::Error),
}
