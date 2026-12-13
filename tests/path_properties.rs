//! Pruebas basadas en propiedades: miles de rutas generadas al azar intentando escapar de la
//! raíz. `is_inside_root` nunca debe aceptar una ruta que, resuelta, quede afuera.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use impeque::path_guard::{is_inside_root, normalize};
use proptest::prelude::*;

const ROOT: &str = r"C:\Users\Ana\AppData\Local\Temp";

/// Componentes con los que se arman las rutas: normales, trucos y caracteres raros.
fn component() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("..".to_owned()),
        Just(".".to_owned()),
        Just("CON".to_owned()),
        Just("nul.txt".to_owned()),
        Just("x.".to_owned()),
        Just("x ".to_owned()),
        Just("a:b".to_owned()),
        Just("TEMP".to_owned()),
        Just("ñandú".to_owned()),
        Just("Ⅻ".to_owned()),
        "[a-zA-Z0-9_]{1,8}",
        "[a-z]{1,4}\\.[a-z]{1,3}",
    ]
}

fn separator() -> impl Strategy<Value = &'static str> {
    prop_oneof![Just("\\"), Just("/"), Just("\\\\")]
}

/// Resolución léxica de `..` y `.`: qué ruta pediría realmente Windows.
fn lexical_resolve(path: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in path
        .replace('/', "\\")
        .split('\\')
        .filter(|p| !p.is_empty())
    {
        match part {
            "." => {}
            ".." => {
                out.pop();
            }
            other => out.push(other.trim_end_matches(['.', ' ']).to_lowercase()),
        }
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5_000))]

    #[test]
    fn accepted_paths_always_resolve_inside_root(
        parts in prop::collection::vec((separator(), component()), 1..8)
    ) {
        let mut path = ROOT.to_owned();
        for (sep, comp) in &parts {
            path.push_str(sep);
            path.push_str(comp);
        }
        if is_inside_root(&PathBuf::from(&path), &PathBuf::from(ROOT)) {
            let resolved = lexical_resolve(&path);
            let root = lexical_resolve(ROOT);
            prop_assert!(resolved.len() > root.len(), "{path}");
            prop_assert_eq!(&resolved[..root.len()], &root[..], "{}", path);
        }
    }

    #[test]
    fn root_spelling_variants_are_equivalent(upper in any::<bool>(), verbatim in any::<bool>()) {
        let mut root = if upper { ROOT.to_uppercase() } else { ROOT.to_lowercase() };
        if verbatim {
            root = format!(r"\\?\{root}");
        }
        let child = PathBuf::from(format!(r"{root}\archivo.tmp"));
        prop_assert!(is_inside_root(&child, &PathBuf::from(ROOT)));
        prop_assert!(!is_inside_root(&PathBuf::from(&root), &PathBuf::from(ROOT)));
    }

    #[test]
    fn sibling_and_other_drive_paths_are_never_inside(name in "[a-zA-Z0-9]{1,8}") {
        let root = PathBuf::from(ROOT);
        let sibling = PathBuf::from(format!(r"{ROOT}{name}\x"));
        let other_drive = PathBuf::from(format!(r"D:\Users\Ana\AppData\Local\Temp\{name}"));
        prop_assert!(!is_inside_root(&sibling, &root));
        prop_assert!(!is_inside_root(&other_drive, &root));
    }

    #[test]
    fn normalize_never_panics(raw in "\\PC{0,40}") {
        let _ = normalize(&PathBuf::from(raw));
    }
}
