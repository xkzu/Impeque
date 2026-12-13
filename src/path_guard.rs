//! Validación de rutas: la última línea de defensa antes de borrar.
//!
//! Todas las funciones fallan cerradas: ante una ruta ambigua (relativa, con `..`, con flujos
//! alternativos `archivo:flujo`, nombres de dispositivo como `CON`...) responden "no es segura".

use std::path::Path;

use crate::error::CategoryError;

/// Profundidad mínima de una raíz limpiable: unidad + dos carpetas (`C:\Windows\Temp`).
const MIN_ROOT_DEPTH: usize = 3;

/// Marca interna para distinguir rutas UNC de rutas con letra de unidad.
const UNC_TOKEN: &str = r"\\unc";

/// Carpetas del sistema que jamás pueden formar parte de una raíz limpiable.
const FORBIDDEN_COMPONENTS: [&str; 3] = ["system32", "syswow64", "winsxs"];

/// Nombres reservados de dispositivos de Windows.
const RESERVED_NAMES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Convierte una ruta absoluta en componentes normalizados (minúsculas, sin prefijo `\\?\`).
///
/// Devuelve `None` si la ruta es relativa o contiene cualquier componente sospechoso.
#[must_use]
pub fn normalize(path: &Path) -> Option<Vec<String>> {
    let raw = path.to_str()?.replace('/', "\\");
    let (is_unc, rest) = strip_prefix(&raw);
    let mut parts: Vec<String> = Vec::new();
    if is_unc {
        parts.push(UNC_TOKEN.to_owned());
    }
    for (index, comp) in rest.split('\\').filter(|c| !c.is_empty()).enumerate() {
        let lower = comp.to_lowercase();
        let is_drive = !is_unc && index == 0;
        if !is_valid_component(&lower, is_drive) {
            return None;
        }
        parts.push(lower);
    }
    let has_anchor = is_unc || parts.first().is_some_and(|p| is_drive_component(p));
    (has_anchor && parts.len() > 1).then_some(parts)
}

/// `true` solo si `path` está estrictamente dentro de `root` (nunca igual a la raíz).
#[must_use]
pub fn is_inside_root(path: &Path, root: &Path) -> bool {
    match (normalize(path), normalize(root)) {
        (Some(p), Some(r)) => p.len() > r.len() && p[..r.len()] == r[..],
        _ => false,
    }
}

/// Comprueba que una raíz canónica es razonable para limpiar.
///
/// `expected_leaf` es el nombre que debe tener la última carpeta (p. ej. `temp`). Así, aunque
/// alguien cambie la variable `TEMP` para que apunte a `Documentos`, la limpieza se niega.
/// Se acepta además una subcarpeta numérica de la esperada (`...\Temp\2`), que es lo que usa
/// Escritorio remoto para separar sesiones.
///
/// # Errors
/// [`CategoryError::UnsafeRoot`] si la raíz no pasa alguna comprobación.
pub fn validate_root(root: &Path, expected_leaf: &str) -> Result<(), CategoryError> {
    let unsafe_root = || CategoryError::UnsafeRoot(root.to_path_buf());
    let parts = normalize(root).ok_or_else(unsafe_root)?;
    if parts.len() < MIN_ROOT_DEPTH {
        return Err(unsafe_root());
    }
    if parts
        .iter()
        .any(|p| FORBIDDEN_COMPONENTS.contains(&p.as_str()))
    {
        return Err(unsafe_root());
    }
    if leaf_matches(&parts, &expected_leaf.to_lowercase()) {
        Ok(())
    } else {
        Err(unsafe_root())
    }
}

fn leaf_matches(parts: &[String], expected: &str) -> bool {
    let last = parts.last().map(String::as_str);
    if last == Some(expected) {
        return true;
    }
    let is_session_dir = last.is_some_and(|l| l.chars().all(|c| c.is_ascii_digit()));
    let parent = parts.len().checked_sub(2).map(|i| parts[i].as_str());
    is_session_dir && parent == Some(expected) && parts.len() > MIN_ROOT_DEPTH
}

fn strip_prefix(raw: &str) -> (bool, &str) {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        return (true, rest);
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        return (false, rest);
    }
    if let Some(rest) = raw.strip_prefix(r"\\") {
        // `\\.\` es el espacio de dispositivos: nunca es una ruta de archivo limpiable.
        if rest.starts_with(".\\") || rest.starts_with("?\\") {
            return (true, "");
        }
        return (true, rest);
    }
    (false, raw)
}

fn is_drive_component(comp: &str) -> bool {
    let bytes = comp.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn is_valid_component(comp: &str, is_drive: bool) -> bool {
    if is_drive {
        return is_drive_component(comp);
    }
    if comp == "." || comp == ".." || comp.contains(':') {
        return false;
    }
    // Windows ignora puntos y espacios finales: "a." y "a" son el mismo archivo.
    if comp.ends_with('.') || comp.ends_with(' ') {
        return false;
    }
    if comp
        .chars()
        .any(|c| c.is_control() || "<>\"|?*".contains(c))
    {
        return false;
    }
    let stem = comp.split('.').next().unwrap_or(comp);
    !RESERVED_NAMES.contains(&stem.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn normalize_handles_verbatim_and_case() {
        let a = normalize(&p(r"\\?\C:\Users\Ana\AppData\Local\Temp")).unwrap();
        let b = normalize(&p(r"c:\users\ana\appdata\local\temp")).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn normalize_handles_unc_forms() {
        let a = normalize(&p(r"\\?\UNC\server\share\temp")).unwrap();
        let b = normalize(&p(r"\\server\share\temp")).unwrap();
        assert_eq!(a, b);
        assert_eq!(a[0], UNC_TOKEN);
    }

    #[test]
    fn normalize_rejects_ambiguous_paths() {
        for bad in [
            r"relative\path",
            r"C:\temp\..\windows",
            r"C:\temp\.\x",
            r"C:\temp\file.txt:stream",
            r"C:\temp\CON",
            r"C:\temp\nul.txt",
            r"C:\temp\trailing.",
            r"C:\temp\trailing ",
            r"C:\temp\wild*card",
            r"\\.\PhysicalDrive0\x",
            r"\\?\GLOBALROOT\x",
            r"C:",
            r"C:\",
            "",
        ] {
            assert!(normalize(&p(bad)).is_none(), "debió rechazar {bad}");
        }
    }

    #[test]
    fn normalize_accepts_forward_slashes() {
        assert!(normalize(&p("C:/Windows/Temp")).is_some());
    }

    #[test]
    fn inside_root_requires_strict_descendant() {
        let root = p(r"C:\Windows\Temp");
        assert!(is_inside_root(&p(r"C:\Windows\Temp\a.tmp"), &root));
        assert!(is_inside_root(&p(r"\\?\c:\windows\temp\sub\a.tmp"), &root));
        assert!(!is_inside_root(&p(r"C:\Windows\Temp"), &root));
        assert!(!is_inside_root(&p(r"C:\Windows\TempX\a"), &root));
        assert!(!is_inside_root(&p(r"C:\Windows\System32\a"), &root));
        assert!(!is_inside_root(&p(r"D:\Windows\Temp\a"), &root));
        assert!(!is_inside_root(&p(r"C:\Windows\Temp\..\x"), &root));
        assert!(!is_inside_root(&p(r"C:\Windows\Temp\a"), &p("relative")));
    }

    #[test]
    fn validate_root_accepts_expected_folders() {
        validate_root(&p(r"\\?\C:\Users\Ana\AppData\Local\Temp"), "Temp").unwrap();
        validate_root(&p(r"C:\Windows\Temp"), "temp").unwrap();
        validate_root(&p(r"C:\Windows\Prefetch"), "prefetch").unwrap();
        validate_root(&p(r"C:\Users\Ana\AppData\Local\Temp\2"), "temp").unwrap();
    }

    #[test]
    fn validate_root_rejects_dangerous_folders() {
        for (bad, leaf) in [
            (r"C:\", "temp"),
            (r"C:\Temp", "temp"),
            (r"C:\Users\Ana\Documents", "temp"),
            (r"C:\Windows\System32\Temp", "temp"),
            (r"C:\Windows\SysWOW64\Temp", "temp"),
            (r"C:\Windows\WinSxS\Temp", "temp"),
            (r"C:\Windows\Temp\..\System32", "temp"),
            (r"C:\Windows\2", "temp"),
            (r"C:\Windows\Temp\abc", "temp"),
            ("relative", "temp"),
        ] {
            let err = validate_root(&p(bad), leaf).unwrap_err();
            assert!(matches!(err, CategoryError::UnsafeRoot(_)), "{bad}");
        }
    }
}
