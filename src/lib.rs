//! Núcleo de impeque: qué se limpia y cómo se borra de forma segura.
//!
//! La interfaz gráfica vive en el binario (`src/ui/`) y solo consume este crate, así que el
//! núcleo se puede reutilizar más adelante desde una CLI o una tarea programada.
//!
//! Reglas de diseño que este crate garantiza:
//! - Nunca se sigue un enlace simbólico, junction ni ningún otro reparse point.
//! - Nunca se borra nada fuera de la raíz canónica de una categoría.
//! - El crate no tiene acceso a red: no depende de ningún crate de red (lo vigila `cargo deny`).

#![deny(unsafe_code)]

pub mod app_data;
pub mod categories;
pub mod category;
pub mod error;
pub mod format;
pub mod fs;
pub mod i18n;
pub mod path_guard;
#[allow(unsafe_code)] // único módulo con FFI; cada bloque está justificado con `SAFETY:`
pub mod platform;
pub mod registry;
pub mod renderer;
pub mod settings;
pub mod walker;
