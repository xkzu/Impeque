//! Implementaciones concretas de [`Category`].

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::category::{Category, CategoryInfo, CleanOptions, Cleaner, Scanner};
use crate::error::CategoryError;
use crate::fs::FileSystem;
use crate::path_guard;
use crate::walker::{self, CleanReport, Rules, ScanSummary};

const SECONDS_PER_HOUR: u64 = 3600;

/// Cómo se construyen las reglas de una carpeta a partir de las opciones del usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgePolicy {
    /// Se respeta la antigüedad mínima que eligió el usuario.
    UserSetting,
    /// Se borra sin mirar la fecha (cachés que el sistema regenera).
    Ignore,
}

/// Categoría basada en una carpeta del disco.
pub struct DirectoryCategory {
    info: CategoryInfo,
    root: PathBuf,
    expected_leaf: &'static str,
    rules: Rules,
    age_policy: AgePolicy,
    fs: Arc<dyn FileSystem>,
}

/// Datos para construir una [`DirectoryCategory`].
pub struct DirectorySpec {
    /// Información descriptiva.
    pub info: CategoryInfo,
    /// Carpeta raíz (sin canonicalizar).
    pub root: PathBuf,
    /// Nombre que debe tener la última carpeta de la raíz.
    pub expected_leaf: &'static str,
    /// Reglas base; `min_age` se recalcula según `age_policy`.
    pub rules: Rules,
    /// Política de antigüedad.
    pub age_policy: AgePolicy,
}

impl DirectoryCategory {
    /// Crea la categoría.
    #[must_use]
    pub fn new(spec: DirectorySpec, fs: Arc<dyn FileSystem>) -> Self {
        Self {
            info: spec.info,
            root: spec.root,
            expected_leaf: spec.expected_leaf,
            rules: spec.rules,
            age_policy: spec.age_policy,
            fs,
        }
    }

    /// Resuelve y valida la raíz. Se hace en cada operación: la carpeta pudo cambiar.
    fn safe_root(&self) -> Result<PathBuf, CategoryError> {
        let canonical =
            self.fs
                .canonicalize(&self.root)
                .map_err(|source| CategoryError::RootUnavailable {
                    path: self.root.clone(),
                    source,
                })?;
        path_guard::validate_root(&canonical, self.expected_leaf)?;
        Ok(canonical)
    }

    fn rules_for(&self, options: CleanOptions) -> Rules {
        let min_age = match self.age_policy {
            AgePolicy::UserSetting => Some(Duration::from_secs(
                u64::from(options.min_age_hours) * SECONDS_PER_HOUR,
            )),
            AgePolicy::Ignore => None,
        };
        Rules {
            min_age,
            ..self.rules.clone()
        }
    }
}

impl Scanner for DirectoryCategory {
    fn scan(&self, options: &CleanOptions) -> Result<ScanSummary, CategoryError> {
        let root = self.safe_root()?;
        let rules = self.rules_for(*options);
        Ok(walker::scan(
            self.fs.as_ref(),
            &root,
            &rules,
            SystemTime::now(),
        ))
    }
}

impl Cleaner for DirectoryCategory {
    fn clean(&self, options: &CleanOptions) -> Result<CleanReport, CategoryError> {
        let root = self.safe_root()?;
        let rules = self.rules_for(*options);
        let report = walker::clean(self.fs.as_ref(), &root, &rules, SystemTime::now());
        log::info!("{:?} en {}: {report:?}", self.info.id, root.display());
        Ok(report)
    }
}

impl Category for DirectoryCategory {
    fn info(&self) -> CategoryInfo {
        self.info
    }
}

/// Acceso a la papelera de reciclaje (implementación real en `platform`).
pub trait RecycleBin: Send + Sync {
    /// Cantidad de elementos y bytes en la papelera de todas las unidades.
    ///
    /// # Errors
    /// Error de la API de Windows.
    fn query(&self) -> std::io::Result<ScanSummary>;

    /// Vacía la papelera sin mostrar diálogos.
    ///
    /// # Errors
    /// Error de la API de Windows.
    fn empty(&self) -> std::io::Result<()>;
}

/// Categoría de la papelera de reciclaje.
pub struct RecycleBinCategory {
    bin: Arc<dyn RecycleBin>,
}

impl RecycleBinCategory {
    /// Crea la categoría.
    #[must_use]
    pub fn new(bin: Arc<dyn RecycleBin>) -> Self {
        Self { bin }
    }
}

impl Scanner for RecycleBinCategory {
    fn scan(&self, _options: &CleanOptions) -> Result<ScanSummary, CategoryError> {
        self.bin.query().map_err(CategoryError::RecycleBin)
    }
}

impl Cleaner for RecycleBinCategory {
    fn clean(&self, _options: &CleanOptions) -> Result<CleanReport, CategoryError> {
        let before = self.bin.query().map_err(CategoryError::RecycleBin)?;
        if before.files == 0 {
            return Ok(CleanReport::default());
        }
        self.bin.empty().map_err(CategoryError::RecycleBin)?;
        log::info!("papelera vaciada: {before:?}");
        Ok(CleanReport {
            removed_files: before.files,
            freed_bytes: before.bytes,
            ..CleanReport::default()
        })
    }
}

impl Category for RecycleBinCategory {
    fn info(&self) -> CategoryInfo {
        CategoryInfo {
            id: crate::category::CategoryId::RecycleBin,
            requires_admin: false,
            enabled_by_default: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::category::CategoryId;
    use crate::error::RemoveError;
    use crate::fs::{Entry, EntryKind};
    use crate::walker::NameFilter;
    use std::io;
    use std::path::Path;
    use std::sync::Mutex;

    struct OneFileFs {
        canonical: io::Result<PathBuf>,
        removed: Mutex<Vec<PathBuf>>,
        age: Duration,
    }

    impl OneFileFs {
        fn new(canonical: &str, age: Duration) -> Self {
            Self {
                canonical: Ok(PathBuf::from(canonical)),
                removed: Mutex::default(),
                age,
            }
        }
    }

    impl FileSystem for OneFileFs {
        fn list_dir(&self, dir: &Path) -> io::Result<Vec<Entry>> {
            Ok(vec![Entry {
                path: dir.join("a.tmp"),
                kind: EntryKind::File,
                size: 42,
                last_touched: SystemTime::now() - self.age,
            }])
        }

        fn canonicalize(&self, _path: &Path) -> io::Result<PathBuf> {
            match &self.canonical {
                Ok(p) => Ok(p.clone()),
                Err(e) => Err(io::Error::new(e.kind(), "x")),
            }
        }

        fn remove(&self, path: &Path, _root: &Path, _kind: EntryKind) -> Result<(), RemoveError> {
            self.removed.lock().unwrap().push(path.to_path_buf());
            Ok(())
        }
    }

    fn spec(root: &str, age_policy: AgePolicy) -> DirectorySpec {
        DirectorySpec {
            info: CategoryInfo {
                id: CategoryId::UserTemp,
                requires_admin: false,
                enabled_by_default: true,
            },
            root: PathBuf::from(root),
            expected_leaf: "temp",
            rules: Rules {
                min_age: None,
                name_filter: NameFilter::Any,
                recursive: true,
                remove_empty_dirs: true,
            },
            age_policy,
        }
    }

    const OPTS: CleanOptions = CleanOptions { min_age_hours: 24 };
    const DAY: Duration = Duration::from_secs(24 * 3600);

    #[test]
    fn directory_category_scans_and_cleans_inside_validated_root() {
        let fs = Arc::new(OneFileFs::new(r"C:\Users\Ana\AppData\Local\Temp", 2 * DAY));
        let cat = DirectoryCategory::new(spec("ignored", AgePolicy::UserSetting), fs.clone());
        assert_eq!(cat.info().id, CategoryId::UserTemp);
        assert_eq!(cat.scan(&OPTS).unwrap().bytes, 42);
        assert_eq!(cat.clean(&OPTS).unwrap().removed_files, 1);
        assert_eq!(fs.removed.lock().unwrap().len(), 1);
    }

    #[test]
    fn user_age_setting_is_respected_and_ignore_policy_skips_it() {
        let young = Arc::new(OneFileFs::new(r"C:\Windows\Temp", Duration::from_secs(60)));
        let respectful = DirectoryCategory::new(spec("x", AgePolicy::UserSetting), young.clone());
        assert_eq!(respectful.scan(&OPTS).unwrap().files, 0);
        let eager = DirectoryCategory::new(spec("x", AgePolicy::Ignore), young);
        assert_eq!(eager.scan(&OPTS).unwrap().files, 1);
    }

    #[test]
    fn unsafe_root_is_refused_before_touching_anything() {
        let fs = Arc::new(OneFileFs::new(r"C:\Users\Ana\Documents", 2 * DAY));
        let cat = DirectoryCategory::new(spec("x", AgePolicy::UserSetting), fs.clone());
        assert!(matches!(cat.scan(&OPTS), Err(CategoryError::UnsafeRoot(_))));
        assert!(matches!(
            cat.clean(&OPTS),
            Err(CategoryError::UnsafeRoot(_))
        ));
        assert!(fs.removed.lock().unwrap().is_empty());
    }

    #[test]
    fn missing_root_reports_root_unavailable() {
        let mut fs = OneFileFs::new("x", DAY);
        fs.canonical = Err(io::Error::from(io::ErrorKind::NotFound));
        let cat = DirectoryCategory::new(spec("C:\\nope", AgePolicy::Ignore), Arc::new(fs));
        assert!(matches!(
            cat.scan(&OPTS),
            Err(CategoryError::RootUnavailable { .. })
        ));
    }

    #[derive(Default)]
    struct FakeBin {
        items: Mutex<ScanSummary>,
        fail: bool,
    }

    impl RecycleBin for FakeBin {
        fn query(&self) -> io::Result<ScanSummary> {
            if self.fail {
                return Err(io::Error::other("api"));
            }
            Ok(*self.items.lock().unwrap())
        }

        fn empty(&self) -> io::Result<()> {
            *self.items.lock().unwrap() = ScanSummary::default();
            Ok(())
        }
    }

    #[test]
    fn recycle_bin_reports_what_it_freed() {
        let bin = Arc::new(FakeBin {
            items: Mutex::new(ScanSummary {
                files: 3,
                bytes: 900,
            }),
            fail: false,
        });
        let cat = RecycleBinCategory::new(bin.clone());
        assert_eq!(cat.info().id, CategoryId::RecycleBin);
        assert_eq!(cat.scan(&OPTS).unwrap().files, 3);
        let report = cat.clean(&OPTS).unwrap();
        assert_eq!(report.removed_files, 3);
        assert_eq!(report.freed_bytes, 900);
        assert_eq!(cat.clean(&OPTS).unwrap(), CleanReport::default());
    }

    #[test]
    fn recycle_bin_errors_are_reported() {
        let cat = RecycleBinCategory::new(Arc::new(FakeBin {
            fail: true,
            ..FakeBin::default()
        }));
        assert!(matches!(cat.scan(&OPTS), Err(CategoryError::RecycleBin(_))));
        assert!(matches!(
            cat.clean(&OPTS),
            Err(CategoryError::RecycleBin(_))
        ));
    }
}
