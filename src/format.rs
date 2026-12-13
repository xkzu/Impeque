//! Formato de tamaños para mostrar al usuario.

use crate::i18n::Lang;

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
const STEP: f64 = 1024.0;

/// Formatea bytes en la unidad más grande que deje el número sobre 1, con un decimal.
/// Usa coma decimal en español y punto en inglés, como Windows en cada idioma.
#[must_use]
pub fn format_bytes(bytes: u64, lang: Lang) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    #[allow(clippy::cast_precision_loss)] // un decimal de precisión basta para mostrar
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= STEP && unit < UNITS.len() - 1 {
        value /= STEP;
        unit += 1;
    }
    let text = format!("{value:.1} {}", UNITS[unit]);
    match lang {
        Lang::Es => text.replace('.', ","),
        Lang::En => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_values_are_bytes() {
        assert_eq!(format_bytes(0, Lang::Es), "0 B");
        assert_eq!(format_bytes(1023, Lang::En), "1023 B");
    }

    #[test]
    fn decimal_separator_follows_language() {
        assert_eq!(format_bytes(1536, Lang::Es), "1,5 KB");
        assert_eq!(format_bytes(1536, Lang::En), "1.5 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024 * 1024, Lang::Es), "5,0 GB");
    }

    #[test]
    fn huge_values_stop_at_terabytes() {
        assert_eq!(format_bytes(u64::MAX, Lang::En), "16777216.0 TB");
    }
}
