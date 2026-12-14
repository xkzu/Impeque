//! Textos de la interfaz en español (neutro, con "tú") e inglés.
//!
//! Cada idioma es una constante de tipo [`Texts`]: si falta un texto en algún idioma, el programa
//! no compila. Los textos con números son funciones para manejar plurales.

use serde::{Deserialize, Serialize};

use crate::category::CategoryId;

/// Idioma de la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Lang {
    /// Español latino neutro (por defecto).
    #[default]
    Es,
    /// Inglés.
    En,
}

impl Lang {
    /// Todos los idiomas disponibles, en el orden del selector.
    pub const ALL: [Self; 2] = [Self::Es, Self::En];

    /// Textos del idioma.
    #[must_use]
    pub const fn texts(self) -> &'static Texts {
        match self {
            Self::Es => &ES,
            Self::En => &EN,
        }
    }

    /// Código corto para el selector (`ES`, `EN`).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Es => "ES",
            Self::En => "EN",
        }
    }

    /// Nombre del idioma escrito en ese mismo idioma.
    #[must_use]
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::Es => "Español",
            Self::En => "English",
        }
    }

    /// Idioma del primer arranque según el idioma de la interfaz de Windows (su `LANGID`).
    ///
    /// Windows en español (de cualquier país) abre en español; en cualquier otro idioma, en
    /// inglés, que es el más universal de los dos. Un `LANGID` 0 (Windows no lo informó) deja
    /// el idioma por defecto.
    #[must_use]
    pub const fn from_windows_langid(langid: u16) -> Self {
        if langid == 0 {
            return Self::Es;
        }
        if langid & PRIMARY_LANGUAGE_MASK == LANG_SPANISH {
            Self::Es
        } else {
            Self::En
        }
    }
}

/// Los 10 bits bajos de un `LANGID` son el idioma; los altos, la variante del país.
const PRIMARY_LANGUAGE_MASK: u16 = 0x03FF;
/// Idioma primario "español" en un `LANGID` (`LANG_SPANISH` de Windows).
const LANG_SPANISH: u16 = 0x0A;

/// Nombre y descripción de una categoría.
#[derive(Debug)]
pub struct CategoryText {
    /// Nombre corto.
    pub name: &'static str,
    /// Explicación para el tooltip.
    pub description: &'static str,
}

/// Formateador de textos con una cantidad.
pub type CountFn = fn(u64) -> String;
/// Formateador de textos con una cantidad y un tamaño ya formateado.
pub type CountSizeFn = fn(u64, &str) -> String;
/// Formateador de textos con un tamaño ya formateado.
pub type SizeFn = fn(&str) -> String;

/// Todos los textos de la interfaz.
#[derive(Debug)]
pub struct Texts {
    pub app_title: &'static str,
    pub theme_label: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub language_label: &'static str,
    pub analyze: &'static str,
    pub clean: &'static str,
    pub analyzing: &'static str,
    pub cleaning: &'static str,
    pub not_analyzed: &'static str,
    pub nothing_selected: &'static str,
    pub needs_admin_badge: &'static str,
    pub admin_hint: &'static str,
    pub relaunch_admin: &'static str,
    pub relaunch_failed: &'static str,
    pub running_as_admin: &'static str,
    pub min_age_label: &'static str,
    pub min_age_hint: &'static str,
    pub confirm_title: &'static str,
    pub confirm_yes: &'static str,
    pub confirm_no: &'static str,
    pub error_root_unavailable: &'static str,
    pub error_unsafe_root: &'static str,
    pub error_recycle_bin: &'static str,
    pub hero_ready: &'static str,
    pub hero_ready_hint: &'static str,
    pub can_free: &'static str,
    pub space_freed: &'static str,
    pub categories_heading: &'static str,
    pub window_close: &'static str,
    pub window_minimize: &'static str,
    pub window_maximize: &'static str,
    pub hours: CountFn,
    pub found: CountSizeFn,
    pub freed: CountSizeFn,
    pub skipped_in_use: CountFn,
    pub skipped_links: CountFn,
    pub errors: CountFn,
    pub total_found: SizeFn,
    pub total_freed: SizeFn,
    pub confirm_body: SizeFn,
    pub user_temp: CategoryText,
    pub windows_temp: CategoryText,
    pub recycle_bin: CategoryText,
    pub thumbnails: CategoryText,
    pub prefetch: CategoryText,
}

impl Texts {
    /// Nombre y descripción de una categoría.
    #[must_use]
    pub const fn category(&self, id: CategoryId) -> &CategoryText {
        match id {
            CategoryId::UserTemp => &self.user_temp,
            CategoryId::WindowsTemp => &self.windows_temp,
            CategoryId::RecycleBin => &self.recycle_bin,
            CategoryId::Thumbnails => &self.thumbnails,
            CategoryId::Prefetch => &self.prefetch,
        }
    }
}

const fn plural_es(n: u64, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// Español latino neutro: se tutea, nunca se usa voseo.
pub static ES: Texts = Texts {
    app_title: "Impeque",
    theme_label: "Tema",
    theme_dark: "Oscuro",
    theme_light: "Claro",
    language_label: "Idioma",
    analyze: "Analizar",
    clean: "Limpiar",
    analyzing: "Analizando…",
    cleaning: "Limpiando…",
    not_analyzed: "Sin analizar",
    nothing_selected: "Selecciona al menos una categoría.",
    needs_admin_badge: "Requiere administrador",
    admin_hint: "Algunas categorías necesitan permisos de administrador.",
    relaunch_admin: "Reiniciar como administrador",
    relaunch_failed: "No se pudo reiniciar como administrador (¿cancelaste el aviso de Windows?).",
    running_as_admin: "Ejecutando como administrador",
    min_age_label: "Borrar temporales con más de",
    min_age_hint: "Los archivos más nuevos se respetan para no interrumpir instalaciones en curso.",
    confirm_title: "Confirmar limpieza",
    confirm_yes: "Sí, limpiar",
    confirm_no: "Cancelar",
    error_root_unavailable: "No se pudo acceder a la carpeta.",
    error_unsafe_root: "La carpeta no es segura para limpiar; se omitió.",
    error_recycle_bin: "Windows no permitió consultar o vaciar la papelera.",
    hero_ready: "Listo para analizar",
    hero_ready_hint: "Revisa cuánto espacio ocupan los temporales antes de borrar nada.",
    can_free: "Puedes liberar",
    space_freed: "Espacio liberado",
    categories_heading: "Qué limpiar",
    window_close: "Cerrar",
    window_minimize: "Minimizar",
    window_maximize: "Maximizar",
    hours: |n| format!("{n} {}", plural_es(n, "hora", "horas")),
    found: |n, size| format!("{n} {} · {size}", plural_es(n, "archivo", "archivos")),
    freed: |n, size| {
        format!(
            "{n} {} {} · {size}",
            plural_es(n, "archivo", "archivos"),
            plural_es(n, "borrado", "borrados")
        )
    },
    skipped_in_use: |n| format!("{n} en uso {}", plural_es(n, "omitido", "omitidos")),
    skipped_links: |n| {
        format!(
            "{n} {} {}",
            plural_es(n, "enlace", "enlaces"),
            plural_es(n, "ignorado", "ignorados")
        )
    },
    errors: |n| format!("{n} {}", plural_es(n, "error", "errores")),
    total_found: |size| format!("Puedes liberar {size}"),
    total_freed: |size| format!("Se liberaron {size}"),
    confirm_body: |size| {
        format!(
            "Se borrarán aproximadamente {size}. Esta acción no se puede deshacer. ¿Quieres continuar?"
        )
    },
    user_temp: CategoryText {
        name: "Temporales de usuario",
        description: "Archivos temporales que dejan los programas en tu carpeta %TEMP%.",
    },
    windows_temp: CategoryText {
        name: "Temporales de Windows",
        description: "Archivos temporales del sistema en C:\\Windows\\Temp.",
    },
    recycle_bin: CategoryText {
        name: "Papelera de reciclaje",
        description: "Vacía la papelera de todas las unidades.",
    },
    thumbnails: CategoryText {
        name: "Caché de miniaturas",
        description: "Vistas previas de imágenes del Explorador; Windows las vuelve a generar. \
                      Las que estén en uso se omiten.",
    },
    prefetch: CategoryText {
        name: "Prefetch",
        description: "Datos que Windows usa para abrir programas más rápido. Si los borras, \
                      las aplicaciones pueden tardar un poco más en abrir las primeras veces.",
    },
};

const fn plural_en(n: u64, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// Inglés.
pub static EN: Texts = Texts {
    app_title: "Impeque",
    theme_label: "Theme",
    theme_dark: "Dark",
    theme_light: "Light",
    language_label: "Language",
    analyze: "Analyze",
    clean: "Clean",
    analyzing: "Analyzing…",
    cleaning: "Cleaning…",
    not_analyzed: "Not analyzed",
    nothing_selected: "Select at least one category.",
    needs_admin_badge: "Requires administrator",
    admin_hint: "Some categories need administrator permissions.",
    relaunch_admin: "Restart as administrator",
    relaunch_failed: "Could not restart as administrator (did you cancel the Windows prompt?).",
    running_as_admin: "Running as administrator",
    min_age_label: "Delete temporary files older than",
    min_age_hint: "Newer files are kept so installations in progress are not interrupted.",
    confirm_title: "Confirm cleanup",
    confirm_yes: "Yes, clean",
    confirm_no: "Cancel",
    error_root_unavailable: "The folder could not be accessed.",
    error_unsafe_root: "The folder is not safe to clean; it was skipped.",
    error_recycle_bin: "Windows did not allow querying or emptying the Recycle Bin.",
    hero_ready: "Ready to scan",
    hero_ready_hint: "See how much space temporary files take before deleting anything.",
    can_free: "You can free",
    space_freed: "Space freed",
    categories_heading: "What to clean",
    window_close: "Close",
    window_minimize: "Minimize",
    window_maximize: "Maximize",
    hours: |n| format!("{n} {}", plural_en(n, "hour", "hours")),
    found: |n, size| format!("{n} {} · {size}", plural_en(n, "file", "files")),
    freed: |n, size| format!("{n} {} deleted · {size}", plural_en(n, "file", "files")),
    skipped_in_use: |n| format!("{n} in use skipped"),
    skipped_links: |n| format!("{n} {} ignored", plural_en(n, "link", "links")),
    errors: |n| format!("{n} {}", plural_en(n, "error", "errors")),
    total_found: |size| format!("You can free {size}"),
    total_freed: |size| format!("{size} freed"),
    confirm_body: |size| {
        format!("About {size} will be deleted. This cannot be undone. Do you want to continue?")
    },
    user_temp: CategoryText {
        name: "User temporary files",
        description: "Temporary files left by programs in your %TEMP% folder.",
    },
    windows_temp: CategoryText {
        name: "Windows temporary files",
        description: "System temporary files in C:\\Windows\\Temp.",
    },
    recycle_bin: CategoryText {
        name: "Recycle Bin",
        description: "Empties the Recycle Bin on every drive.",
    },
    thumbnails: CategoryText {
        name: "Thumbnail cache",
        description: "Explorer image previews; Windows rebuilds them. Files in use are skipped.",
    },
    prefetch: CategoryText {
        name: "Prefetch",
        description: "Data Windows uses to start programs faster. If you delete it, apps may \
                      take a little longer to open the first few times.",
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: [CategoryId; 5] = [
        CategoryId::UserTemp,
        CategoryId::WindowsTemp,
        CategoryId::RecycleBin,
        CategoryId::Thumbnails,
        CategoryId::Prefetch,
    ];

    /// Todos los textos de un idioma, con los formateadores evaluados en singular y plural.
    fn all_strings(t: &Texts) -> Vec<String> {
        let mut out: Vec<String> = [
            t.app_title,
            t.theme_label,
            t.theme_dark,
            t.theme_light,
            t.language_label,
            t.analyze,
            t.clean,
            t.analyzing,
            t.cleaning,
            t.not_analyzed,
            t.nothing_selected,
            t.needs_admin_badge,
            t.admin_hint,
            t.relaunch_admin,
            t.relaunch_failed,
            t.running_as_admin,
            t.min_age_label,
            t.min_age_hint,
            t.confirm_title,
            t.confirm_yes,
            t.confirm_no,
            t.error_root_unavailable,
            t.error_unsafe_root,
            t.error_recycle_bin,
            t.hero_ready,
            t.hero_ready_hint,
            t.can_free,
            t.space_freed,
            t.categories_heading,
            t.window_close,
            t.window_minimize,
            t.window_maximize,
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        for n in [0, 1, 2] {
            out.push((t.hours)(n));
            out.push((t.found)(n, "1 KB"));
            out.push((t.freed)(n, "1 KB"));
            out.push((t.skipped_in_use)(n));
            out.push((t.skipped_links)(n));
            out.push((t.errors)(n));
        }
        out.push((t.total_found)("1 KB"));
        out.push((t.total_freed)("1 KB"));
        out.push((t.confirm_body)("1 KB"));
        for id in IDS {
            out.push(t.category(id).name.to_owned());
            out.push(t.category(id).description.to_owned());
        }
        out
    }

    #[test]
    fn every_text_is_present_in_both_languages() {
        for lang in Lang::ALL {
            for text in all_strings(lang.texts()) {
                assert_ne!(text.trim(), "", "texto vacío en {lang:?}");
            }
            assert_ne!(lang.native_name(), "");
            assert_eq!(lang.code().len(), 2);
        }
    }

    #[test]
    fn spanish_never_uses_voseo() {
        const VOSEO: [&str; 15] = [
            "podés", "querés", "tenés", "sabés", "elegí", "fijate", "mirá", "avisá", "decime",
            "dejá", "usá", "hacé", "borrá", "cancelá", "vos",
        ];
        for text in all_strings(&ES) {
            let lower = text.to_lowercase();
            for word in lower.split(|c: char| !c.is_alphabetic()) {
                assert!(!VOSEO.contains(&word), "voseo «{word}» en: {text}");
            }
        }
    }

    #[test]
    fn spanish_is_the_default_language() {
        assert_eq!(Lang::default(), Lang::Es);
    }

    #[test]
    fn windows_in_spanish_starts_in_spanish() {
        // es-ES (internacional), es-CL, es-MX, es-AR, es-419 (Latinoamérica).
        for langid in [0x0C0A, 0x340A, 0x080A, 0x2C0A, 0x580A] {
            assert_eq!(Lang::from_windows_langid(langid), Lang::Es, "{langid:#06X}");
        }
    }

    #[test]
    fn any_other_windows_language_starts_in_english() {
        // en-US, en-GB, pt-BR, fr-FR, de-DE, ja-JP.
        for langid in [0x0409, 0x0809, 0x0416, 0x040C, 0x0407, 0x0411] {
            assert_eq!(Lang::from_windows_langid(langid), Lang::En, "{langid:#06X}");
        }
    }

    #[test]
    fn unknown_windows_language_keeps_the_default() {
        assert_eq!(Lang::from_windows_langid(0), Lang::default());
    }

    #[test]
    fn plurals_are_correct() {
        assert_eq!((ES.found)(1, "1 KB"), "1 archivo · 1 KB");
        assert_eq!((ES.found)(2, "1 KB"), "2 archivos · 1 KB");
        assert_eq!((ES.freed)(1, "1 KB"), "1 archivo borrado · 1 KB");
        assert_eq!((EN.hours)(1), "1 hour");
        assert_eq!((EN.hours)(24), "24 hours");
    }
}
