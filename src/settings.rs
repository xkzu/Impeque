//! Preferencias del usuario. Se guardan entre sesiones con la persistencia de eframe.

use serde::{Deserialize, Serialize};

use crate::category::CleanOptions;
use crate::i18n::Lang;

/// Antigüedad mínima por defecto de los temporales que se borran.
pub const DEFAULT_MIN_AGE_HOURS: u32 = 24;
/// Valores que ofrece el selector de antigüedad.
pub const MIN_AGE_CHOICES: [u32; 5] = [0, 1, 24, 72, 168];

/// Tema visual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Theme {
    /// Oscuro (por defecto).
    #[default]
    Dark,
    /// Claro.
    Light,
}

/// Preferencias persistentes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Tema visual.
    pub theme: Theme,
    /// Idioma.
    pub lang: Lang,
    /// Antigüedad mínima de los temporales que se borran.
    pub min_age_hours: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            lang: Lang::Es,
            min_age_hours: DEFAULT_MIN_AGE_HOURS,
        }
    }
}

impl Settings {
    /// Opciones de limpieza derivadas de las preferencias.
    #[must_use]
    pub const fn clean_options(&self) -> CleanOptions {
        CleanOptions {
            min_age_hours: self.min_age_hours,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_is_dark_and_spanish() {
        let s = Settings::default();
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.lang, Lang::Es);
        assert_eq!(s.clean_options().min_age_hours, DEFAULT_MIN_AGE_HOURS);
        assert!(MIN_AGE_CHOICES.contains(&DEFAULT_MIN_AGE_HOURS));
    }
}
