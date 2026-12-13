//! Contrato de una categoría de limpieza.
//!
//! Interfaces pequeñas: quien solo necesita analizar depende de [`Scanner`], quien limpia de
//! [`Cleaner`]. [`Category`] los junta con la información descriptiva que necesita la UI.
//!
//! Contrato que cumple toda implementación (sustitución de Liskov):
//! - `scan` nunca modifica el disco.
//! - `clean` nunca borra fuera de su raíz ni sigue enlaces.

use crate::error::CategoryError;
use crate::walker::{CleanReport, ScanSummary};

/// Identificador estable de cada categoría. La UI lo usa para traducir nombre y descripción.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CategoryId {
    /// `%TEMP%` del usuario.
    UserTemp,
    /// `C:\Windows\Temp`.
    WindowsTemp,
    /// Papelera de reciclaje.
    RecycleBin,
    /// Caché de miniaturas del Explorador.
    Thumbnails,
    /// `C:\Windows\Prefetch`.
    Prefetch,
}

/// Datos descriptivos de una categoría.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CategoryInfo {
    /// Identificador.
    pub id: CategoryId,
    /// Si hace falta ejecutar como administrador.
    pub requires_admin: bool,
    /// Si aparece marcada al abrir la aplicación.
    pub enabled_by_default: bool,
}

/// Opciones que elige el usuario y aplican a todas las categorías.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanOptions {
    /// Antigüedad mínima (en horas) de los archivos temporales que se borran.
    pub min_age_hours: u32,
}

/// Analiza sin modificar nada.
pub trait Scanner {
    /// Calcula qué se liberaría.
    ///
    /// # Errors
    /// Ver [`CategoryError`].
    fn scan(&self, options: &CleanOptions) -> Result<ScanSummary, CategoryError>;
}

/// Limpia.
pub trait Cleaner {
    /// Borra lo que corresponda.
    ///
    /// # Errors
    /// Ver [`CategoryError`].
    fn clean(&self, options: &CleanOptions) -> Result<CleanReport, CategoryError>;
}

/// Una categoría completa: descripción + análisis + limpieza.
pub trait Category: Scanner + Cleaner + Send + Sync {
    /// Información descriptiva.
    fn info(&self) -> CategoryInfo;
}
