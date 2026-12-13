//! Registro de categorías. Agregar una categoría nueva es agregarla aquí (abierto/cerrado):
//! el resto de la aplicación trabaja con `dyn Category` y no se entera.

use std::path::PathBuf;
use std::sync::Arc;

use crate::categories::{
    AgePolicy, DirectoryCategory, DirectorySpec, RecycleBin, RecycleBinCategory,
};
use crate::category::{Category, CategoryId, CategoryInfo};
use crate::fs::FileSystem;
use crate::walker::{NameFilter, Rules};

/// Carpetas conocidas del sistema, resueltas una vez al arrancar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownPaths {
    /// `%TEMP%` del usuario.
    pub user_temp: PathBuf,
    /// `%SystemRoot%\Temp`.
    pub windows_temp: PathBuf,
    /// `%LOCALAPPDATA%\Microsoft\Windows\Explorer`.
    pub explorer_cache: PathBuf,
    /// `%SystemRoot%\Prefetch`.
    pub prefetch: PathBuf,
}

/// Construye todas las categorías en el orden en que se muestran.
#[must_use]
pub fn build(
    paths: &KnownPaths,
    fs: &Arc<dyn FileSystem>,
    bin: Arc<dyn RecycleBin>,
) -> Vec<Arc<dyn Category>> {
    let dir = |spec: DirectorySpec| -> Arc<dyn Category> {
        Arc::new(DirectoryCategory::new(spec, Arc::clone(fs)))
    };
    vec![
        dir(temp_spec(
            CategoryId::UserTemp,
            paths.user_temp.clone(),
            false,
        )),
        dir(temp_spec(
            CategoryId::WindowsTemp,
            paths.windows_temp.clone(),
            true,
        )),
        Arc::new(RecycleBinCategory::new(bin)),
        dir(thumbnails_spec(paths.explorer_cache.clone())),
        dir(prefetch_spec(paths.prefetch.clone())),
    ]
}

fn temp_spec(id: CategoryId, root: PathBuf, requires_admin: bool) -> DirectorySpec {
    DirectorySpec {
        info: CategoryInfo {
            id,
            requires_admin,
            enabled_by_default: true,
        },
        root,
        expected_leaf: "temp",
        rules: Rules {
            min_age: None,
            name_filter: NameFilter::Any,
            recursive: true,
            remove_empty_dirs: true,
        },
        age_policy: AgePolicy::UserSetting,
    }
}

fn thumbnails_spec(root: PathBuf) -> DirectorySpec {
    DirectorySpec {
        info: CategoryInfo {
            id: CategoryId::Thumbnails,
            requires_admin: false,
            enabled_by_default: true,
        },
        root,
        expected_leaf: "explorer",
        rules: Rules {
            min_age: None,
            name_filter: NameFilter::PrefixSuffix {
                prefix: "thumbcache_",
                suffix: ".db",
            },
            recursive: false,
            remove_empty_dirs: false,
        },
        age_policy: AgePolicy::Ignore,
    }
}

fn prefetch_spec(root: PathBuf) -> DirectorySpec {
    DirectorySpec {
        info: CategoryInfo {
            id: CategoryId::Prefetch,
            requires_admin: true,
            // Borrarlo hace que las apps abran algo más lento las primeras veces.
            enabled_by_default: false,
        },
        root,
        expected_leaf: "prefetch",
        rules: Rules {
            min_age: None,
            name_filter: NameFilter::PrefixSuffix {
                prefix: "",
                suffix: ".pf",
            },
            recursive: false,
            remove_empty_dirs: false,
        },
        age_policy: AgePolicy::Ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::RemoveError;
    use crate::fs::{Entry, EntryKind};
    use crate::walker::ScanSummary;
    use std::io;
    use std::path::Path;

    struct NoFs;
    impl FileSystem for NoFs {
        fn list_dir(&self, _dir: &Path) -> io::Result<Vec<Entry>> {
            Ok(Vec::new())
        }
        fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
            Ok(path.to_path_buf())
        }
        fn remove(&self, _p: &Path, _r: &Path, _k: EntryKind) -> Result<(), RemoveError> {
            Ok(())
        }
    }

    struct NoBin;
    impl RecycleBin for NoBin {
        fn query(&self) -> io::Result<ScanSummary> {
            Ok(ScanSummary::default())
        }
        fn empty(&self) -> io::Result<()> {
            Ok(())
        }
    }

    fn paths() -> KnownPaths {
        KnownPaths {
            user_temp: PathBuf::from(r"C:\Users\Ana\AppData\Local\Temp"),
            windows_temp: PathBuf::from(r"C:\Windows\Temp"),
            explorer_cache: PathBuf::from(r"C:\Users\Ana\AppData\Local\Microsoft\Windows\Explorer"),
            prefetch: PathBuf::from(r"C:\Windows\Prefetch"),
        }
    }

    #[test]
    fn registry_has_every_category_in_display_order() {
        let fs: Arc<dyn FileSystem> = Arc::new(NoFs);
        let cats = build(&paths(), &fs, Arc::new(NoBin));
        let ids: Vec<CategoryId> = cats.iter().map(|c| c.info().id).collect();
        assert_eq!(
            ids,
            [
                CategoryId::UserTemp,
                CategoryId::WindowsTemp,
                CategoryId::RecycleBin,
                CategoryId::Thumbnails,
                CategoryId::Prefetch,
            ]
        );
    }

    #[test]
    fn admin_and_default_flags_match_the_design() {
        let fs: Arc<dyn FileSystem> = Arc::new(NoFs);
        let cats = build(&paths(), &fs, Arc::new(NoBin));
        let admin: Vec<bool> = cats.iter().map(|c| c.info().requires_admin).collect();
        let defaults: Vec<bool> = cats.iter().map(|c| c.info().enabled_by_default).collect();
        assert_eq!(admin, [false, true, false, false, true]);
        assert_eq!(defaults, [true, true, true, true, false]);
    }

    #[test]
    fn test_doubles_are_inert() {
        assert!(NoFs.canonicalize(Path::new("x")).is_ok());
        assert!(
            NoFs.remove(Path::new("x"), Path::new("y"), EntryKind::File)
                .is_ok()
        );
        assert!(NoBin.empty().is_ok());
    }

    #[test]
    fn every_known_root_passes_validation() {
        let fs: Arc<dyn FileSystem> = Arc::new(NoFs);
        let opts = crate::category::CleanOptions { min_age_hours: 24 };
        for cat in build(&paths(), &fs, Arc::new(NoBin)) {
            cat.scan(&opts).unwrap();
        }
    }
}
