//! Tests de seguridad: la herramienta jamás debe borrar fuera de su raíz, aunque alguien
//! prepare trampas con enlaces dentro de una carpeta temporal (el ataque clásico contra
//! limpiadores que corren como administrador).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use common::{DAY, Sandbox, junction, temp_rules, write_aged};
use impeque::categories::{AgePolicy, DirectoryCategory, DirectorySpec};
use impeque::category::{CategoryId, CategoryInfo, CleanOptions, Cleaner, Scanner};
use impeque::error::{CategoryError, RemoveError};
use impeque::fs::{EntryKind, FileSystem};
use impeque::platform::WindowsFileSystem;
use impeque::walker;

/// Una carpeta "víctima" fuera de la raíz, con un archivo viejo que no debe desaparecer.
struct Victim {
    sb: Sandbox,
    file: PathBuf,
}

impl Victim {
    fn new() -> Self {
        let sb = Sandbox::new();
        let file = sb.path("importante.txt");
        write_aged(&file, "datos del sistema", 10 * DAY);
        Self { sb, file }
    }

    fn assert_intact(&self) {
        assert_eq!(fs::read_to_string(&self.file).unwrap(), "datos del sistema");
    }
}

#[test]
fn junction_to_outside_folder_is_never_followed() {
    let victim = Victim::new();
    let sb = Sandbox::new();
    junction(&sb.path("trampa"), &victim.sb.root);

    let scan = walker::scan(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(scan.files, 0, "el análisis no entra en la junction");
    let report = walker::clean(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );

    assert_eq!(report.skipped_links, 1);
    victim.assert_intact();
    assert!(
        sb.path("trampa").exists(),
        "la junction misma queda intacta"
    );
}

#[test]
fn file_symlink_to_outside_is_never_followed() {
    let victim = Victim::new();
    let sb = Sandbox::new();
    let link = sb.path("enlace.txt");
    // Crear symlinks requiere modo desarrollador o administrador; sin eso no hay nada que probar.
    if std::os::windows::fs::symlink_file(&victim.file, &link).is_err() {
        return;
    }
    let report = walker::clean(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );
    assert_eq!(report.skipped_links, 1);
    victim.assert_intact();
}

#[test]
fn hardlink_removal_never_destroys_the_original() {
    let victim = Victim::new();
    let sb = Sandbox::new();
    let link = sb.path("hardlink.txt");
    fs::hard_link(&victim.file, &link).unwrap();

    let _ = walker::clean(
        &WindowsFileSystem,
        &sb.root,
        &temp_rules(),
        SystemTime::now(),
    );

    victim.assert_intact();
}

#[test]
fn toctou_swap_of_a_folder_for_a_junction_is_detected() {
    let victim = Victim::new();
    let sb = Sandbox::new();
    // 1. El análisis ve un archivo normal dentro de `sub`.
    write_aged(&sb.path(r"sub\importante.txt"), "basura", 10 * DAY);
    let target = sb.path(r"sub\importante.txt");
    // 2. Antes de borrar, el atacante cambia `sub` por una junction hacia la víctima.
    fs::remove_dir_all(sb.path("sub")).unwrap();
    junction(&sb.path("sub"), &victim.sb.root);

    // 3. El borrado por handle detecta que la ruta real quedó fuera de la raíz.
    let result = WindowsFileSystem.remove(&target, &sb.root, EntryKind::File);

    assert!(
        matches!(result, Err(RemoveError::OutsideRoot)),
        "{result:?}"
    );
    victim.assert_intact();
}

#[test]
fn paths_outside_root_are_refused_before_opening() {
    let victim = Victim::new();
    let sb = Sandbox::new();
    let result = WindowsFileSystem.remove(&victim.file, &sb.root, EntryKind::File);
    assert!(matches!(result, Err(RemoveError::OutsideRoot)));
    let sneaky = sb
        .root
        .join(r"..\..")
        .join(victim.file.file_name().unwrap());
    let result = WindowsFileSystem.remove(&sneaky, &sb.root, EntryKind::File);
    assert!(matches!(result, Err(RemoveError::OutsideRoot)));
    victim.assert_intact();
}

#[test]
fn alternate_data_streams_are_refused() {
    let sb = Sandbox::new();
    write_aged(&sb.path("a.txt"), "x", 2 * DAY);
    let stream = PathBuf::from(format!("{}:oculto", sb.path("a.txt").display()));
    let result = WindowsFileSystem.remove(&stream, &sb.root, EntryKind::File);
    assert!(matches!(result, Err(RemoveError::OutsideRoot)));
}

#[test]
fn removing_a_junction_as_directory_is_refused() {
    let victim = Victim::new();
    let sb = Sandbox::new();
    junction(&sb.path("trampa"), &victim.sb.root);
    let result = WindowsFileSystem.remove(&sb.path("trampa"), &sb.root, EntryKind::Dir);
    assert!(matches!(result, Err(RemoveError::IsLink)), "{result:?}");
    victim.assert_intact();
}

#[test]
fn kind_mismatch_and_missing_entries_are_reported() {
    let sb = Sandbox::new();
    fs::create_dir(sb.path("dir")).unwrap();
    write_aged(&sb.path(r"full\f.txt"), "x", 2 * DAY);

    let as_file = WindowsFileSystem.remove(&sb.path("dir"), &sb.root, EntryKind::File);
    assert!(matches!(as_file, Err(RemoveError::KindMismatch)));
    let missing = WindowsFileSystem.remove(&sb.path("nada"), &sb.root, EntryKind::File);
    assert!(matches!(missing, Err(RemoveError::NotFound)));
    let not_empty = WindowsFileSystem.remove(&sb.path("full"), &sb.root, EntryKind::Dir);
    assert!(
        matches!(not_empty, Err(RemoveError::NotEmpty)),
        "{not_empty:?}"
    );
}

#[test]
fn tampered_temp_variable_pointing_to_documents_is_refused() {
    // Simula `TEMP` cambiado para apuntar a una carpeta de documentos.
    let sb = Sandbox::new();
    let documents = sb.path("Documents");
    write_aged(&documents.join("tesis.docx"), "años de trabajo", 30 * DAY);
    let category = DirectoryCategory::new(
        DirectorySpec {
            info: CategoryInfo {
                id: CategoryId::UserTemp,
                requires_admin: false,
                enabled_by_default: true,
            },
            root: documents.clone(),
            expected_leaf: "temp",
            rules: temp_rules(),
            age_policy: AgePolicy::UserSetting,
        },
        Arc::new(WindowsFileSystem),
    );
    let options = CleanOptions { min_age_hours: 0 };

    assert!(matches!(
        category.scan(&options),
        Err(CategoryError::UnsafeRoot(_))
    ));
    assert!(matches!(
        category.clean(&options),
        Err(CategoryError::UnsafeRoot(_))
    ));
    assert!(documents.join("tesis.docx").exists());
}

#[test]
fn junction_as_category_root_is_resolved_and_validated() {
    // Si `TEMP` es una junction hacia una carpeta que no se llama Temp, se rechaza.
    let victim = Victim::new();
    let sb = Sandbox::new();
    let fake_temp = sb.path("Temp");
    junction(&fake_temp, &victim.sb.root);
    let category = DirectoryCategory::new(
        DirectorySpec {
            info: CategoryInfo {
                id: CategoryId::UserTemp,
                requires_admin: false,
                enabled_by_default: true,
            },
            root: fake_temp,
            expected_leaf: "temp",
            rules: temp_rules(),
            age_policy: AgePolicy::Ignore,
        },
        Arc::new(WindowsFileSystem),
    );
    let result = category.clean(&CleanOptions { min_age_hours: 0 });
    assert!(
        matches!(result, Err(CategoryError::UnsafeRoot(_))),
        "{result:?}"
    );
    victim.assert_intact();
}
