//! Recorrido y limpieza de un árbol de carpetas, independiente de Windows.
//!
//! `scan` solo lee. `clean` vuelve a recorrer el árbol desde cero (no confía en el resultado del
//! análisis previo, que pudo quedar viejo) y delega cada borrado en [`FileSystem::remove`], que
//! hace la comprobación definitiva contra la raíz.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::error::RemoveError;
use crate::fs::{Entry, EntryKind, FileSystem};

/// Filtro por nombre de archivo (sin distinguir mayúsculas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameFilter {
    /// Cualquier archivo.
    Any,
    /// Archivos cuyo nombre empieza y termina con lo indicado (p. ej. `thumbcache_` + `.db`).
    PrefixSuffix {
        /// Prefijo en minúsculas.
        prefix: &'static str,
        /// Sufijo en minúsculas.
        suffix: &'static str,
    },
}

impl NameFilter {
    /// `true` si el nombre pasa el filtro.
    #[must_use]
    pub fn matches(&self, name: &str) -> bool {
        match self {
            Self::Any => true,
            Self::PrefixSuffix { prefix, suffix } => {
                let lower = name.to_lowercase();
                lower.starts_with(prefix) && lower.ends_with(suffix)
            }
        }
    }
}

/// Reglas de qué se considera basura dentro de una raíz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rules {
    /// Antigüedad mínima para borrar; `None` borra sin importar la fecha.
    pub min_age: Option<Duration>,
    /// Filtro de nombre.
    pub name_filter: NameFilter,
    /// Si se entra en subcarpetas.
    pub recursive: bool,
    /// Si se borran las subcarpetas que queden vacías (nunca la raíz).
    pub remove_empty_dirs: bool,
}

/// Resultado de un análisis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanSummary {
    /// Archivos que se borrarían.
    pub files: u64,
    /// Bytes que se liberarían.
    pub bytes: u64,
}

/// Resultado de una limpieza.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CleanReport {
    /// Archivos borrados.
    pub removed_files: u64,
    /// Carpetas vacías borradas.
    pub removed_dirs: u64,
    /// Bytes liberados.
    pub freed_bytes: u64,
    /// Archivos omitidos porque otro programa los está usando o no hay permisos.
    pub skipped_in_use: u64,
    /// Enlaces y reparse points que se dejaron intactos.
    pub skipped_links: u64,
    /// Errores inesperados (detalle en el log).
    pub errors: u64,
}

impl CleanReport {
    /// Suma dos reportes.
    #[must_use]
    pub fn merge(self, other: Self) -> Self {
        Self {
            removed_files: self.removed_files + other.removed_files,
            removed_dirs: self.removed_dirs + other.removed_dirs,
            freed_bytes: self.freed_bytes + other.freed_bytes,
            skipped_in_use: self.skipped_in_use + other.skipped_in_use,
            skipped_links: self.skipped_links + other.skipped_links,
            errors: self.errors + other.errors,
        }
    }
}

/// Analiza `root` sin modificar nada.
#[must_use]
pub fn scan(fs: &dyn FileSystem, root: &Path, rules: &Rules, now: SystemTime) -> ScanSummary {
    let mut summary = ScanSummary::default();
    walk(fs, root, rules, &mut |entry| {
        if entry.kind == EntryKind::File && is_candidate(entry, rules, now) {
            summary.files += 1;
            summary.bytes += entry.size;
        }
    });
    summary
}

/// Limpia `root` según `rules`.
#[must_use]
pub fn clean(fs: &dyn FileSystem, root: &Path, rules: &Rules, now: SystemTime) -> CleanReport {
    let mut report = CleanReport::default();
    let mut dirs: Vec<Entry> = Vec::new();
    let walk_errors = walk(fs, root, rules, &mut |entry| match entry.kind {
        EntryKind::Link => report.skipped_links += 1,
        EntryKind::Dir => dirs.push(entry.clone()),
        EntryKind::File if is_candidate(entry, rules, now) => {
            let outcome = fs.remove(&entry.path, root, EntryKind::File);
            record_file(&mut report, entry, outcome);
        }
        EntryKind::File => {}
    });
    report.errors += walk_errors;
    if rules.remove_empty_dirs {
        remove_empty_dirs(fs, root, rules, now, &dirs, &mut report);
    }
    report
}

/// Recorre el árbol en profundidad sin seguir enlaces. Devuelve cuántas carpetas no se pudieron
/// leer (la raíz incluida).
fn walk(fs: &dyn FileSystem, root: &Path, rules: &Rules, visit: &mut dyn FnMut(&Entry)) -> u64 {
    let mut errors = 0;
    let mut pending: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs.list_dir(&dir) else {
            log::warn!("no se pudo leer {}", dir.display());
            errors += 1;
            continue;
        };
        for entry in &entries {
            if entry.kind == EntryKind::Dir && rules.recursive {
                pending.push(entry.path.clone());
            }
            if entry.kind != EntryKind::Dir || rules.recursive {
                visit(entry);
            }
        }
    }
    errors
}

fn is_candidate(entry: &Entry, rules: &Rules, now: SystemTime) -> bool {
    rules.name_filter.matches(&entry.file_name()) && is_old_enough(entry, rules, now)
}

fn is_old_enough(entry: &Entry, rules: &Rules, now: SystemTime) -> bool {
    let Some(min_age) = rules.min_age else {
        return true;
    };
    // Una fecha en el futuro (reloj cambiado) cuenta como reciente: ante la duda, no se borra.
    now.duration_since(entry.last_touched)
        .is_ok_and(|age| age >= min_age)
}

fn record_file(report: &mut CleanReport, entry: &Entry, outcome: Result<(), RemoveError>) {
    match outcome {
        Ok(()) => {
            report.removed_files += 1;
            report.freed_bytes += entry.size;
        }
        Err(RemoveError::InUse | RemoveError::AccessDenied) => report.skipped_in_use += 1,
        Err(RemoveError::IsLink | RemoveError::OutsideRoot) => report.skipped_links += 1,
        Err(RemoveError::NotFound) => {}
        Err(other) => {
            log::warn!("no se pudo borrar {}: {other}", entry.path.display());
            report.errors += 1;
        }
    }
}

fn remove_empty_dirs(
    fs: &dyn FileSystem,
    root: &Path,
    rules: &Rules,
    now: SystemTime,
    dirs: &[Entry],
    report: &mut CleanReport,
) {
    // Los hijos se descubren después que sus padres: recorriendo al revés se vacía de abajo hacia
    // arriba. Una carpeta recién creada (instalador en curso) se respeta igual que un archivo.
    for dir in dirs.iter().rev().filter(|d| is_old_enough(d, rules, now)) {
        match fs.remove(&dir.path, root, EntryKind::Dir) {
            Ok(()) => report.removed_dirs += 1,
            Err(RemoveError::IsLink | RemoveError::OutsideRoot) => report.skipped_links += 1,
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::Entry;
    use std::collections::{BTreeMap, BTreeSet};
    use std::io;
    use std::sync::Mutex;

    const HOUR: Duration = Duration::from_secs(3600);

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000)
    }

    /// Sistema de archivos en memoria: mapa de ruta → entrada.
    #[derive(Default)]
    struct FakeFs {
        entries: Mutex<BTreeMap<PathBuf, Entry>>,
        unreadable: BTreeSet<PathBuf>,
        fail_with: BTreeMap<PathBuf, fn() -> RemoveError>,
    }

    impl FakeFs {
        fn add(&self, path: &str, kind: EntryKind, size: u64, age: Duration) {
            let entry = Entry {
                path: PathBuf::from(path),
                kind,
                size,
                last_touched: now() - age,
            };
            self.entries
                .lock()
                .unwrap()
                .insert(PathBuf::from(path), entry);
        }

        fn exists(&self, path: &str) -> bool {
            self.entries.lock().unwrap().contains_key(Path::new(path))
        }
    }

    impl FileSystem for FakeFs {
        fn list_dir(&self, dir: &Path) -> io::Result<Vec<Entry>> {
            if self.unreadable.contains(dir) {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            let entries = self.entries.lock().unwrap();
            Ok(entries
                .values()
                .filter(|e| e.path.parent() == Some(dir))
                .cloned()
                .collect())
        }

        fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
            Ok(path.to_path_buf())
        }

        fn remove(&self, path: &Path, root: &Path, kind: EntryKind) -> Result<(), RemoveError> {
            assert!(crate::path_guard::is_inside_root(path, root));
            if let Some(make_error) = self.fail_with.get(path) {
                return Err(make_error());
            }
            let mut entries = self.entries.lock().unwrap();
            let has_children = entries.keys().any(|k| k.parent() == Some(path));
            if kind == EntryKind::Dir && has_children {
                return Err(RemoveError::NotEmpty);
            }
            entries
                .remove(path)
                .map(|_| ())
                .ok_or(RemoveError::NotFound)
        }
    }

    fn temp_rules() -> Rules {
        Rules {
            min_age: Some(24 * HOUR),
            name_filter: NameFilter::Any,
            recursive: true,
            remove_empty_dirs: true,
        }
    }

    const ROOT: &str = r"C:\Windows\Temp";

    #[test]
    fn scan_counts_only_old_files_and_does_not_modify() {
        let fs = FakeFs::default();
        fs.add(r"C:\Windows\Temp\old.tmp", EntryKind::File, 100, 48 * HOUR);
        fs.add(r"C:\Windows\Temp\new.tmp", EntryKind::File, 50, HOUR);
        fs.add(r"C:\Windows\Temp\sub", EntryKind::Dir, 0, 48 * HOUR);
        fs.add(
            r"C:\Windows\Temp\sub\deep.log",
            EntryKind::File,
            7,
            30 * HOUR,
        );
        let summary = scan(&fs, Path::new(ROOT), &temp_rules(), now());
        assert_eq!(
            summary,
            ScanSummary {
                files: 2,
                bytes: 107
            }
        );
        assert!(fs.exists(r"C:\Windows\Temp\old.tmp"));
    }

    #[test]
    fn clean_removes_old_files_keeps_new_ones_and_empties_dirs() {
        let fs = FakeFs::default();
        fs.add(r"C:\Windows\Temp\old.tmp", EntryKind::File, 100, 48 * HOUR);
        fs.add(r"C:\Windows\Temp\new.tmp", EntryKind::File, 50, HOUR);
        fs.add(r"C:\Windows\Temp\a", EntryKind::Dir, 0, 48 * HOUR);
        fs.add(r"C:\Windows\Temp\a\b", EntryKind::Dir, 0, 48 * HOUR);
        fs.add(r"C:\Windows\Temp\a\b\c.tmp", EntryKind::File, 10, 48 * HOUR);
        fs.add(r"C:\Windows\Temp\fresh", EntryKind::Dir, 0, HOUR);

        let report = clean(&fs, Path::new(ROOT), &temp_rules(), now());

        assert_eq!(report.removed_files, 2);
        assert_eq!(report.freed_bytes, 110);
        assert_eq!(report.removed_dirs, 2);
        assert!(!fs.exists(r"C:\Windows\Temp\a"));
        assert!(fs.exists(r"C:\Windows\Temp\new.tmp"));
        assert!(
            fs.exists(r"C:\Windows\Temp\fresh"),
            "carpeta reciente intacta"
        );
    }

    #[test]
    fn old_dirs_with_recent_files_inside_are_kept() {
        let fs = FakeFs::default();
        fs.add(r"C:\Windows\Temp\setup", EntryKind::Dir, 0, 48 * HOUR);
        fs.add(r"C:\Windows\Temp\setup\part.msi", EntryKind::File, 5, HOUR);
        let report = clean(&fs, Path::new(ROOT), &temp_rules(), now());
        assert_eq!(report.removed_dirs, 0);
        assert!(fs.exists(r"C:\Windows\Temp\setup\part.msi"));
        assert_eq!(
            fs.canonicalize(Path::new(ROOT)).unwrap(),
            PathBuf::from(ROOT)
        );
    }

    #[test]
    fn links_are_never_followed_nor_removed() {
        let fs = FakeFs::default();
        fs.add(r"C:\Windows\Temp\junction", EntryKind::Link, 0, 48 * HOUR);
        let report = clean(&fs, Path::new(ROOT), &temp_rules(), now());
        assert_eq!(report.skipped_links, 1);
        assert!(fs.exists(r"C:\Windows\Temp\junction"));
        assert_eq!(scan(&fs, Path::new(ROOT), &temp_rules(), now()).files, 0);
    }

    #[test]
    fn remove_errors_are_classified() {
        let mut fs = FakeFs::default();
        for name in ["busy", "denied", "link", "outside", "gone", "weird"] {
            fs.add(
                &format!(r"C:\Windows\Temp\{name}"),
                EntryKind::File,
                1,
                48 * HOUR,
            );
        }
        let set = |fs: &mut FakeFs, name: &str, f: fn() -> RemoveError| {
            fs.fail_with
                .insert(PathBuf::from(format!(r"C:\Windows\Temp\{name}")), f);
        };
        set(&mut fs, "busy", || RemoveError::InUse);
        set(&mut fs, "denied", || RemoveError::AccessDenied);
        set(&mut fs, "link", || RemoveError::IsLink);
        set(&mut fs, "outside", || RemoveError::OutsideRoot);
        set(&mut fs, "gone", || RemoveError::NotFound);
        set(&mut fs, "weird", || RemoveError::KindMismatch);

        let report = clean(&fs, Path::new(ROOT), &temp_rules(), now());

        assert_eq!(report.removed_files, 0);
        assert_eq!(report.skipped_in_use, 2);
        assert_eq!(report.skipped_links, 2);
        assert_eq!(report.errors, 1);
    }

    #[test]
    fn dir_removal_errors_are_classified() {
        let mut fs = FakeFs::default();
        fs.add(r"C:\Windows\Temp\swapped", EntryKind::Dir, 0, 48 * HOUR);
        fs.add(r"C:\Windows\Temp\locked", EntryKind::Dir, 0, 48 * HOUR);
        fs.fail_with
            .insert(PathBuf::from(r"C:\Windows\Temp\swapped"), || {
                RemoveError::OutsideRoot
            });
        fs.fail_with
            .insert(PathBuf::from(r"C:\Windows\Temp\locked"), || {
                RemoveError::InUse
            });
        let report = clean(&fs, Path::new(ROOT), &temp_rules(), now());
        assert_eq!(report.skipped_links, 1);
        assert_eq!(report.removed_dirs, 0);
    }

    #[test]
    fn unreadable_dirs_count_as_errors() {
        let mut fs = FakeFs::default();
        fs.add(r"C:\Windows\Temp\locked", EntryKind::Dir, 0, 48 * HOUR);
        fs.unreadable
            .insert(PathBuf::from(r"C:\Windows\Temp\locked"));
        let report = clean(&fs, Path::new(ROOT), &temp_rules(), now());
        assert_eq!(report.errors, 1);
    }

    #[test]
    fn non_recursive_rules_ignore_subdirs_and_apply_name_filter() {
        let fs = FakeFs::default();
        let root = r"C:\Users\Ana\AppData\Local\Microsoft\Windows\Explorer";
        fs.add(
            &format!(r"{root}\thumbcache_256.db"),
            EntryKind::File,
            9,
            HOUR,
        );
        fs.add(
            &format!(r"{root}\THUMBCACHE_idx.DB"),
            EntryKind::File,
            1,
            HOUR,
        );
        fs.add(
            &format!(r"{root}\iconcache_16.db"),
            EntryKind::File,
            5,
            HOUR,
        );
        fs.add(&format!(r"{root}\sub"), EntryKind::Dir, 0, HOUR);
        fs.add(
            &format!(r"{root}\sub\thumbcache_x.db"),
            EntryKind::File,
            3,
            HOUR,
        );
        let rules = Rules {
            min_age: None,
            name_filter: NameFilter::PrefixSuffix {
                prefix: "thumbcache_",
                suffix: ".db",
            },
            recursive: false,
            remove_empty_dirs: false,
        };
        let report = clean(&fs, Path::new(root), &rules, now());
        assert_eq!(report.removed_files, 2);
        assert_eq!(report.freed_bytes, 10);
        assert!(fs.exists(&format!(r"{root}\iconcache_16.db")));
        assert!(fs.exists(&format!(r"{root}\sub\thumbcache_x.db")));
    }

    #[test]
    fn future_timestamps_are_treated_as_recent() {
        let fs = FakeFs::default();
        let entry_time = now() + HOUR;
        fs.entries.lock().unwrap().insert(
            PathBuf::from(r"C:\Windows\Temp\future.tmp"),
            Entry {
                path: PathBuf::from(r"C:\Windows\Temp\future.tmp"),
                kind: EntryKind::File,
                size: 1,
                last_touched: entry_time,
            },
        );
        assert_eq!(scan(&fs, Path::new(ROOT), &temp_rules(), now()).files, 0);
    }

    #[test]
    fn reports_merge_field_by_field() {
        let a = CleanReport {
            removed_files: 1,
            removed_dirs: 2,
            freed_bytes: 3,
            skipped_in_use: 4,
            skipped_links: 5,
            errors: 6,
        };
        let merged = a.merge(a);
        assert_eq!(merged.removed_files, 2);
        assert_eq!(merged.removed_dirs, 4);
        assert_eq!(merged.freed_bytes, 6);
        assert_eq!(merged.skipped_in_use, 8);
        assert_eq!(merged.skipped_links, 10);
        assert_eq!(merged.errors, 12);
    }

    #[test]
    fn entry_file_name_of_root_is_empty() {
        let entry = Entry {
            path: PathBuf::from(r"C:\"),
            kind: EntryKind::Dir,
            size: 0,
            last_touched: now(),
        };
        assert_eq!(entry.file_name(), "");
    }
}
